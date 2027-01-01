use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use calamine::{open_workbook, Reader, Xlsx};
use fita_bench_gen::{cif, dni, generate, iban, nie, Dataset, ERRORS};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn small(seed: u64, out: &Path) -> fita_bench_gen::Summary {
    let dataset = Dataset::load(&root(), "small").expect("small loads");
    let profiles = dataset.profiles(&root()).expect("profiles load");
    generate(&dataset, &profiles, seed, out).expect("small generates")
}

fn digests(dir: &Path) -> BTreeMap<String, String> {
    use sha2::{Digest, Sha256};
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let bytes = std::fs::read(entry.path()).unwrap();
            let digest: String = Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            (entry.file_name().to_string_lossy().into_owned(), digest)
        })
        .collect()
}

#[test]
fn the_same_seed_writes_the_same_bytes() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    small(42, first.path());
    small(42, second.path());
    let first = digests(first.path());
    assert_eq!(first.len(), 7, "{first:?}");
    assert_eq!(first, digests(second.path()));
}

#[test]
fn the_workbook_does_not_say_on_which_system_it_was_made() {
    let dir = tempfile::tempdir().unwrap();
    small(42, dir.path());
    let bytes = std::fs::read(dir.path().join("crm.xlsx")).unwrap();
    let systems: Vec<u8> = bytes
        .windows(6)
        .filter(|window| window.starts_with(b"PK\x01\x02"))
        .map(|window| window[5])
        .collect();
    assert_eq!(systems.len(), 10);
    assert!(systems.iter().all(|system| *system == 3), "{systems:?}");
}

#[test]
fn another_seed_writes_other_data() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    small(42, first.path());
    small(7, second.path());
    let first = digests(first.path());
    let second = digests(second.path());
    assert_ne!(first["truth.csv"], second["truth.csv"]);
    assert_ne!(first["erp.csv"], second["erp.csv"]);
}

fn csv_ids(path: &Path, delimiter: u8, column: &str) -> Vec<(String, csv::StringRecord)> {
    let bytes = std::fs::read(path).unwrap();
    let (text, _, _) = encoding_rs::WINDOWS_1252.decode(&bytes);
    let text = if delimiter == b';' {
        text.into_owned()
    } else {
        String::from_utf8(bytes).unwrap()
    };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let header = reader.headers().unwrap().clone();
    let at = header.iter().position(|name| name == column).unwrap();
    reader
        .records()
        .map(|row| {
            let row = row.unwrap();
            (row[at].to_string(), row)
        })
        .collect()
}

#[test]
fn every_record_is_in_the_truth_once() {
    let dir = tempfile::tempdir().unwrap();
    let summary = small(42, dir.path());
    let records: usize = summary.records.values().sum();
    assert!((10_000..10_010).contains(&records), "{records}");
    assert!(
        (3_500..4_500).contains(&summary.entities),
        "{}",
        summary.entities
    );

    let truth = csv_ids(&dir.path().join("truth.csv"), b',', "source_id");
    assert_eq!(truth.len(), records);
    let keys: BTreeSet<(String, String)> = truth
        .iter()
        .map(|(id, row)| (row[0].to_string(), id.clone()))
        .collect();
    assert_eq!(keys.len(), records, "a source id is in the truth twice");

    let mut written = BTreeSet::new();
    for (id, _) in csv_ids(&dir.path().join("erp.csv"), b';', "codigo") {
        written.insert(("erp".to_string(), id));
    }
    for (id, _) in csv_ids(&dir.path().join("ecommerce.csv"), b',', "customer_id") {
        written.insert(("ecommerce".to_string(), id));
    }
    for (id, _) in csv_ids(&dir.path().join("billing.csv"), b',', "id_cliente") {
        written.insert(("billing".to_string(), id));
    }
    let mut book: Xlsx<_> = open_workbook(dir.path().join("crm.xlsx")).unwrap();
    let sheet = book.worksheet_range("Accounts").unwrap();
    let mut rows = sheet.rows();
    assert_eq!(rows.next().unwrap()[0].to_string(), "Account ID");
    for row in rows {
        written.insert(("crm".to_string(), row[0].to_string()));
    }
    assert_eq!(written, keys);
}

#[test]
fn entities_appear_in_several_sources_and_twice_in_one() {
    let dir = tempfile::tempdir().unwrap();
    let summary = small(42, dir.path());
    let truth = csv_ids(&dir.path().join("truth.csv"), b',', "entity_id");
    let mut sources: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (entity, row) in &truth {
        sources
            .entry(entity.clone())
            .or_default()
            .push(row[0].to_string());
    }
    assert_eq!(sources.len(), summary.entities);
    let spread = sources
        .values()
        .filter(|list| list.iter().collect::<BTreeSet<_>>().len() > 1)
        .count();
    let internal = sources
        .values()
        .filter(|list| list.len() > list.iter().collect::<BTreeSet<_>>().len())
        .count();
    assert!(spread * 2 > summary.entities, "{spread} in several sources");
    let share = internal as f64 / summary.entities as f64;
    assert!(
        (0.05..0.2).contains(&share),
        "{share} with internal duplicates"
    );
}

#[test]
fn the_traps_name_entities_of_the_truth() {
    let dir = tempfile::tempdir().unwrap();
    let summary = small(42, dir.path());
    assert!(summary.traps["name_collisions"] > 50, "{:?}", summary.traps);
    assert!(
        summary.traps["shared_contacts"] > 100,
        "{:?}",
        summary.traps
    );
    let entities: BTreeSet<String> = csv_ids(&dir.path().join("truth.csv"), b',', "entity_id")
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    for (left, row) in csv_ids(&dir.path().join("traps.csv"), b',', "left_entity") {
        assert!(entities.contains(&left), "{left}");
        assert!(entities.contains(&row[2]), "{}", &row[2]);
        assert_ne!(left, &row[2]);
    }
}

#[test]
fn contact_data_is_fictitious() {
    let dir = tempfile::tempdir().unwrap();
    small(42, dir.path());
    for (email, _) in csv_ids(&dir.path().join("ecommerce.csv"), b',', "email") {
        if email.is_empty() {
            continue;
        }
        let domain = email.rsplit('@').next().unwrap().to_lowercase();
        assert!(domain.ends_with(".example"), "{email}");
    }
}

fn valid_tax_id(value: &str) -> Option<&'static str> {
    let normalized = fita_pack_es::tax_id::normalize(value);
    let validation = fita_pack_es::tax_id::validate(&normalized, None);
    validation.warnings.is_empty().then_some(validation.kind?)
}

#[test]
fn identifiers_have_valid_check_digits() {
    for number in [1_000_001, 30_255_426, 99_999_998, 4_711_000, 52_013_377] {
        assert!(valid_tax_id(&dni(number)).is_some(), "{}", dni(number));
    }
    for prefix in ['X', 'Y', 'Z'] {
        for number in [5_208_413, 1_000_004, 7_316_205] {
            let id = nie(prefix, number);
            assert!(valid_tax_id(&id).is_some(), "{id}");
        }
    }
    assert!(fita_bench_gen::is_filler("X0000000T"));
    assert!(fita_bench_gen::is_filler("12345678Z"));
    assert!(!fita_bench_gen::is_filler(&dni(30_255_426)));
    for letter in ['A', 'B', 'E', 'F', 'N', 'P', 'Q', 'S', 'W'] {
        for (province, number) in [(28, 12_345), (8, 0), (46, 99_999), (1, 500)] {
            let id = cif(letter, province, number);
            assert!(valid_tax_id(&id).is_some(), "{id}");
        }
    }
    for (bank, branch, account) in [(49, 1, 1), (2100, 9999, 9_999_999_999), (182, 1234, 42)] {
        let value = iban(bank, branch, account);
        let validation = fita_pack_es::bank::iban::validate(&value, None);
        assert!(
            validation.warnings.is_empty(),
            "{value}: {:?}",
            validation.warnings
        );
    }
}

#[test]
fn every_dataset_and_profile_loads() {
    let mut sizes = Vec::new();
    for name in ["small", "medium", "large", "xlarge"] {
        let dataset = Dataset::load(&root(), name).unwrap();
        let profiles = dataset.profiles(&root()).unwrap();
        assert_eq!(profiles.len(), 4, "{name}");
        for profile in profiles.values() {
            let named: Vec<&str> = profile.errors.keys().map(String::as_str).collect();
            let mut every = ERRORS.to_vec();
            every.sort_unstable();
            assert_eq!(named, every, "{} names every error", profile.name);
        }
        sizes.push(dataset.records);
    }
    assert_eq!(sizes, [10_000, 200_000, 1_000_000, 5_000_000]);
}

#[test]
fn an_unknown_source_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("datasets")).unwrap();
    let text = std::fs::read_to_string(root().join("datasets/small.yaml"))
        .unwrap()
        .replace("  billing:", "  ledger:");
    std::fs::write(dir.path().join("datasets/odd.yaml"), text).unwrap();
    let error = Dataset::load(dir.path(), "odd").unwrap_err().to_string();
    assert!(error.contains("unknown source ledger"), "{error}");
}
