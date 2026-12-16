use std::path::{Path, PathBuf};

use fita_bench_gen::Dataset;
use fita_bench_run::{
    cache_dir, ensure_dataset, result_path, run, source_files, summary, write_result, write_review,
    Machine, Options,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_cache_folder_changes_with_the_seed_and_the_dataset() {
    let small = Dataset::load(&root(), "small").unwrap();
    let cache = Path::new("/cache");
    let first = cache_dir(cache, &small, &root(), 42).unwrap();
    assert_eq!(first, cache_dir(cache, &small, &root(), 42).unwrap());
    assert!(first
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("small-42-"));
    assert_ne!(first, cache_dir(cache, &small, &root(), 7).unwrap());
    let mut changed = small.clone();
    changed.internal_duplicates = 0.06;
    assert_ne!(first, cache_dir(cache, &changed, &root(), 42).unwrap());
}

#[test]
fn a_dataset_is_generated_once_and_then_reused() {
    let dir = tempfile::tempdir().unwrap();
    let mut dataset = Dataset::load(&root(), "small").unwrap();
    dataset.records = 300;
    let data = dir.path().join("tiny");
    assert!(!ensure_dataset(&dataset, &root(), 1, &data).unwrap());
    assert!(ensure_dataset(&dataset, &root(), 1, &data).unwrap());
    assert!(!data.with_extension("partial").exists());
    let names: Vec<String> = source_files(&data)
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["erp.csv", "crm.xlsx", "ecommerce.csv", "billing.csv"]
    );
}

#[test]
fn review_pairs_are_written_as_record_keys() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.csv");
    write_review(&path, &[("erp/100001".into(), "crm/CRM-000002".into())]).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text, "left,right\nerp/100001,crm/CRM-000002\n");
}

#[test]
fn the_machine_is_described() {
    let machine = Machine::detect();
    assert!(machine.cores >= 1);
    assert!(machine.os.contains(std::env::consts::OS));
}

/// Runs `small` from end to end with the fita binary in `FITA_BIN`:
/// `FITA_BIN=../fita/target/release/fita cargo test -- --ignored`.
#[test]
#[ignore = "needs a fita binary in FITA_BIN"]
fn small_runs_from_end_to_end() {
    let fita = std::env::var_os("FITA_BIN").expect("FITA_BIN names the fita binary");
    let dir = tempfile::tempdir().unwrap();
    let result = run(&Options {
        dataset: "small".into(),
        seed: None,
        root: root(),
        fita: PathBuf::from(fita),
        cache: dir.path().join("cache"),
        work: Some(dir.path().join("work")),
        splink: None,
    })
    .unwrap();
    assert_eq!(result.len(), 1);
    let result = result.into_iter().next().unwrap();
    assert_eq!(result.tool, "fita");
    assert!(!result.cached);
    assert!(result.score.records >= 10_000);
    assert_eq!(result.score.missing_records, 0);
    assert!(result.score.unreviewed.pairs.precision > 0.5);
    assert!(dir.path().join("work/project/fita.yaml").is_file());

    let path = write_result(&dir.path().join("results"), &result).unwrap();
    assert_eq!(path, result_path(&dir.path().join("results"), &result));
    assert!(path.ends_with(format!("{}/small.json", result.fita.version)));
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written["schema_version"], 1);
    assert_eq!(written["gen_version"], 1);
    assert!(written["score"]["unreviewed"]["pairs"]["f1"].is_number());
    assert!(summary(&result).contains("pair precision"));
}

#[cfg(unix)]
#[test]
fn a_command_is_measured() {
    use fita_bench_run::measure;
    let ok = measure(&["sh".into(), "-c".into(), "exit 0".into()]).unwrap();
    assert!(ok.success);
    assert!(ok.seconds >= 0.0);
    assert!(ok.peak_memory_bytes.unwrap_or(1) > 0);
    let failed = measure(&["sh".into(), "-c".into(), "exit 3".into()]).unwrap();
    assert!(!failed.success);
    assert!(measure(&[]).is_err());
}
