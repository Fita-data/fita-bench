//! Generator of the Fita benchmark: made-up Spanish companies spread over
//! four sources with controlled errors, and the truth of which record is
//! which entity.
//!
//! The same dataset, profiles and seed give the same bytes on any machine:
//! every random choice comes from ChaCha8 streams seeded from the seed.

mod ids;
pub mod manifest;
mod noise;
mod words;
mod world;
mod write;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::Serialize;

pub use ids::{cif, dni, iban, is_filler, nie};
pub use manifest::{Dataset, Profile, SourcePlan, Traps, ERRORS, SOURCES};
pub use words::Words;
pub use world::{slug, Entity, LegalForm, Trap};

/// Version of the generator. It goes up with any change to what it writes,
/// and every baseline must be computed again.
pub const GEN_VERSION: u32 = 1;

/// Errors of the generator.
#[derive(Debug, thiserror::Error)]
pub enum GenError {
    /// A file could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// What failed.
        source: std::io::Error,
    },
    /// A dataset or profile is not valid.
    #[error("{}: {message}", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        message: String,
    },
    /// A source could not be written.
    #[error("{source_name}: {message}")]
    Write {
        /// The source.
        source_name: String,
        /// What failed.
        message: String,
    },
}

/// One record of a source, with the columns of [`write`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// Its id in the source.
    pub id: String,
    /// The entity it belongs to.
    pub entity: String,
    /// Name or company name.
    pub name: String,
    /// Tax id.
    pub tax_id: String,
    /// Street, number and floor.
    pub street: String,
    /// Postcode.
    pub postcode: String,
    /// City.
    pub city: String,
    /// Phone.
    pub phone: String,
    /// Email.
    pub email: String,
    /// Bank account.
    pub iban: String,
}

/// What was generated, written to `manifest.json`.
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    /// Version of the generator.
    pub gen_version: u32,
    /// The dataset.
    pub dataset: String,
    /// The seed.
    pub seed: u64,
    /// True entities.
    pub entities: usize,
    /// Records by source.
    pub records: BTreeMap<String, usize>,
    /// Trap pairs by kind.
    pub traps: BTreeMap<String, usize>,
    /// sha256 of every file written, by name.
    pub files: BTreeMap<String, String>,
}

/// One entity's place in a source: how many records it has there.
struct Presence {
    entity: usize,
    copies: u32,
}

fn chance(rng: &mut ChaCha8Rng, p: f64) -> bool {
    p > 0.0 && rng.random::<f64>() < p
}

/// The stream of the random generator for one part of the work, so that a
/// change in one part does not move the numbers of the others.
fn stream(seed: u64, part: u64) -> ChaCha8Rng {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    rng.set_stream(part);
    rng
}

/// Which sources have `entity`, and how many records each.
fn place(rng: &mut ChaCha8Rng, dataset: &Dataset, entity: &Entity) -> Vec<(usize, u32)> {
    let mut places = Vec::new();
    for (index, source) in SOURCES.iter().enumerate() {
        let Some(plan) = dataset.sources.get(*source) else {
            continue;
        };
        // The online shop sells more to people than to companies.
        let presence = match (*source, entity.form) {
            ("ecommerce", None) => (plan.presence * 1.6).min(1.0),
            ("ecommerce", Some(_)) => plan.presence * 0.7,
            _ => plan.presence,
        };
        if chance(rng, presence) {
            let copies = if chance(rng, dataset.internal_duplicates) {
                2
            } else {
                1
            };
            places.push((index, copies));
        }
    }
    if places.is_empty() {
        // Every entity is somewhere: in the first source of the dataset.
        let first = SOURCES
            .iter()
            .position(|source| dataset.sources.contains_key(*source))
            .unwrap_or(0);
        places.push((first, 1));
    }
    places
}

/// Generates `dataset` with `profiles` and `seed` into `out`: one file per
/// source, `truth.csv`, `traps.csv` and `manifest.json`.
pub fn generate(
    dataset: &Dataset,
    profiles: &BTreeMap<String, Profile>,
    seed: u64,
    out: &Path,
) -> Result<Summary, GenError> {
    let words = Words::builtin();
    let mut rng = stream(seed, 0);
    let mut world = world::World::new(&words, dataset, &mut rng);
    let mut entities: Vec<Entity> = Vec::new();
    let mut presences: Vec<Vec<Presence>> = (0..SOURCES.len()).map(|_| Vec::new()).collect();
    let mut total: u64 = 0;
    while total < dataset.records {
        let entity = world.entity(&mut rng, None);
        let twin = chance(&mut rng, dataset.traps.name_collisions)
            .then(|| world.entity(&mut rng, Some(&entity)));
        for entity in std::iter::once(entity).chain(twin) {
            if let Some(original) = &entity.lookalike {
                if let Some(left) = entities.iter().rev().find(|e| &e.name == original) {
                    world.traps.push(Trap {
                        left: left.id.clone(),
                        right: entity.id.clone(),
                        kind: "name_collisions",
                    });
                }
            }
            for (source, copies) in place(&mut rng, dataset, &entity) {
                presences[source].push(Presence {
                    entity: entities.len(),
                    copies,
                });
                total += u64::from(copies);
            }
            entities.push(entity);
        }
    }
    world.agency_traps(&entities);

    std::fs::create_dir_all(out).map_err(|source| GenError::Io {
        path: out.to_path_buf(),
        source,
    })?;
    let mut summary = Summary {
        gen_version: GEN_VERSION,
        dataset: dataset.name.clone(),
        seed,
        entities: entities.len(),
        records: BTreeMap::new(),
        traps: BTreeMap::new(),
        files: BTreeMap::new(),
    };
    let mut truth = Vec::new();
    for (index, source) in SOURCES.iter().enumerate() {
        let Some(plan) = dataset.sources.get(*source) else {
            continue;
        };
        let profile = profiles
            .get(&plan.profile)
            .ok_or_else(|| GenError::Invalid {
                path: PathBuf::from(format!("profiles/{}.yaml", plan.profile)),
                message: "the profile was not loaded".into(),
            })?;
        let mut rng = stream(seed, 1 + index as u64);
        let mut records = Vec::new();
        for presence in &presences[index] {
            for _ in 0..presence.copies {
                let other = &entities[rng.random_range(0..entities.len() as u64) as usize];
                records.push(record(
                    &mut rng,
                    &entities[presence.entity],
                    &world.agencies,
                    profile,
                    &other.tax_id,
                ));
            }
        }
        // The order of a source says nothing of the entities.
        records.shuffle(&mut rng);
        for (number, record) in records.iter_mut().enumerate() {
            record.id = write::source_id(source, number + 1);
            truth.push((source.to_string(), record.id.clone(), record.entity.clone()));
        }
        let (name, bytes) = write::source(source, &records)?;
        summary.records.insert(source.to_string(), records.len());
        summary
            .files
            .insert(name.clone(), write::save(out, &name, &bytes)?);
    }

    let truth_bytes = write::truth(&truth)?;
    summary.files.insert(
        "truth.csv".into(),
        write::save(out, "truth.csv", &truth_bytes)?,
    );
    let mut traps = world.traps.clone();
    traps.sort();
    for trap in &traps {
        *summary.traps.entry(trap.kind.to_string()).or_default() += 1;
    }
    let traps_bytes = write::traps(&traps)?;
    summary.files.insert(
        "traps.csv".into(),
        write::save(out, "traps.csv", &traps_bytes)?,
    );
    let manifest = serde_json::to_vec_pretty(&summary).map_err(|error| GenError::Write {
        source_name: "manifest".into(),
        message: error.to_string(),
    })?;
    write::save(out, "manifest.json", &manifest)?;
    Ok(summary)
}

/// One record of `entity` in a source with `profile`.
fn record(
    rng: &mut ChaCha8Rng,
    entity: &Entity,
    agencies: &[world::Agency],
    profile: &Profile,
    other_tax_id: &str,
) -> Record {
    let p = |error: &str| profile.chance(error);
    let address = match &entity.moved {
        Some(moved) if chance(rng, p("company_moves")) => moved,
        _ => &entity.address,
    };

    let mut name = match &entity.lookalike {
        Some(original) if chance(rng, p("name_collisions")) => match entity.form {
            Some(form) => format!("{original} {}", form.short()),
            None => original.clone(),
        },
        _ => entity.legal_name(),
    };
    if chance(rng, p("legal_form_variants")) {
        name = noise::legal_form_variant(rng, entity);
        if let Some(original) = &entity.lookalike {
            if name.starts_with(&entity.name) && chance(rng, p("name_collisions")) {
                name = name.replacen(&entity.name, original, 1);
            }
        }
    }
    if chance(rng, p("abbreviations")) {
        name = noise::abbreviate(&name);
    }
    if chance(rng, p("typos")) {
        name = noise::typo(rng, &name);
    }

    let mut street = if chance(rng, p("address_formats")) {
        noise::address_format(rng, address)
    } else {
        noise::street_line(address)
    };
    if chance(rng, p("typos") / 2.0) {
        street = noise::typo(rng, &street);
    }
    let mut city = address.city.clone();
    if chance(rng, p("case_and_accents")) {
        let accents = noise::case_and_accents(rng, &format!("{name}\u{1}{street}\u{1}{city}"));
        let mut parts = accents.split('\u{1}');
        name = parts.next().unwrap_or_default().to_string();
        street = parts.next().unwrap_or_default().to_string();
        city = parts.next().unwrap_or_default().to_string();
    }
    let mut postcode = address.postcode.clone();
    if chance(rng, p("address_formats") / 4.0) {
        postcode.clear();
    }

    let mut tax_id = entity.tax_id.clone();
    if chance(rng, p("tax_id_noise")) {
        tax_id = noise::tax_id_noise(rng, &tax_id, other_tax_id);
    }

    let agency = entity
        .agency
        .and_then(|index| agencies.get(index))
        .filter(|_| chance(rng, p("shared_contacts")));
    let mut phone = match agency {
        Some(agency) => agency.phone.clone(),
        None if entity.form.is_none() || chance(rng, 0.3) => entity.mobile.clone(),
        None => entity.landline.clone(),
    };
    if chance(rng, p("phone_formats")) {
        if agency.is_none() && rng.random_range(0..4u32) == 0 {
            phone = if phone == entity.mobile {
                entity.landline.clone()
            } else {
                entity.mobile.clone()
            };
        }
        phone = noise::phone_format(rng, &phone);
    }
    let mut email = match agency {
        Some(agency) => agency.email.clone(),
        None => entity.email.clone(),
    };
    if agency.is_none() && chance(rng, p("email_changes")) {
        email = noise::email_change(rng, &email, &entity.other_domain);
    }
    let mut iban = entity.iban.clone();
    if chance(rng, 0.3) {
        // Accounts are often written in groups of four.
        iban = iban
            .as_bytes()
            .chunks(4)
            .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
            .collect::<Vec<_>>()
            .join(" ");
    }

    let missing = p("missing");
    for field in [
        &mut tax_id,
        &mut phone,
        &mut email,
        &mut postcode,
        &mut iban,
    ] {
        if chance(rng, missing) {
            field.clear();
        }
    }
    Record {
        id: String::new(),
        entity: entity.id.clone(),
        name,
        tax_id,
        street,
        postcode,
        city,
        phone,
        email,
        iban,
    }
}
