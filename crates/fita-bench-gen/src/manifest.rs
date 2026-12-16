//! Datasets (`datasets/*.yaml`) and error profiles (`profiles/*.yaml`):
//! everything that decides what is generated, so the same files and seed
//! always give the same data.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::GenError;

/// The four sources, in the order they are generated.
pub const SOURCES: [&str; 4] = ["erp", "crm", "ecommerce", "billing"];

/// A dataset: how many records, from which sources, with which errors.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dataset {
    /// Name, such as `small`.
    pub name: String,
    /// Seed used unless another is given.
    pub seed: u64,
    /// Records to write across all sources.
    pub records: u64,
    /// Share of the entities of a source that it has twice, with another id.
    pub internal_duplicates: f64,
    /// Share of entities that moved: another address in some sources.
    pub company_moves: f64,
    /// Legal forms and their shares: `SL`, `SA`, `SLU`, `self_employed`,
    /// `other`.
    pub legal_forms: BTreeMap<String, f64>,
    /// The sources, by name: the share of entities each has, and its error
    /// profile.
    pub sources: BTreeMap<String, SourcePlan>,
    /// The traps: pairs of records that look alike but are different
    /// entities.
    pub traps: Traps,
}

/// One source of a dataset.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourcePlan {
    /// Share of the entities this source has.
    pub presence: f64,
    /// Name of the error profile, a file of `profiles/`.
    pub profile: String,
}

/// How many traps a dataset has.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Traps {
    /// Agencies (gestorías) whose email and phone some of their clients
    /// give as their own.
    pub agencies: u32,
    /// Clients of each agency.
    pub clients_per_agency: u32,
    /// Share of entities with a twin: another company with almost the same
    /// name and another tax id.
    pub name_collisions: f64,
}

/// An error profile: the probability of each error, per field, in the
/// records of a source.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// Name, such as `erp`.
    pub name: String,
    /// Probability of each error, by name; errors left out do not happen.
    pub errors: BTreeMap<String, f64>,
}

/// Every error a profile can name.
pub const ERRORS: [&str; 12] = [
    "typos",
    "legal_form_variants",
    "abbreviations",
    "case_and_accents",
    "address_formats",
    "tax_id_noise",
    "missing",
    "phone_formats",
    "email_changes",
    "shared_contacts",
    "name_collisions",
    "company_moves",
];

impl Profile {
    /// The probability of `error`, 0 when the profile leaves it out.
    pub fn chance(&self, error: &str) -> f64 {
        self.errors.get(error).copied().unwrap_or(0.0)
    }
}

fn read_yaml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, GenError> {
    let text = std::fs::read_to_string(path).map_err(|source| GenError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_saphyr::from_str(&text).map_err(|error| GenError::Invalid {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

impl Dataset {
    /// Reads `datasets/<name>.yaml` under `root`.
    pub fn load(root: &Path, name: &str) -> Result<Self, GenError> {
        let path = root.join("datasets").join(format!("{name}.yaml"));
        let dataset: Dataset = read_yaml(&path)?;
        dataset.check(&path)?;
        Ok(dataset)
    }

    fn check(&self, path: &Path) -> Result<(), GenError> {
        let invalid = |message: String| GenError::Invalid {
            path: path.to_path_buf(),
            message,
        };
        for name in self.sources.keys() {
            if !SOURCES.contains(&name.as_str()) {
                return Err(invalid(format!(
                    "unknown source {name}; the sources are {}",
                    SOURCES.join(", ")
                )));
            }
        }
        if self.sources.is_empty() || self.records == 0 {
            return Err(invalid("a dataset needs sources and records".into()));
        }
        Ok(())
    }

    /// The profiles its sources name, read from `profiles/` under `root`.
    pub fn profiles(&self, root: &Path) -> Result<BTreeMap<String, Profile>, GenError> {
        let mut profiles = BTreeMap::new();
        for plan in self.sources.values() {
            if profiles.contains_key(&plan.profile) {
                continue;
            }
            let path = root.join("profiles").join(format!("{}.yaml", plan.profile));
            let profile: Profile = read_yaml(&path)?;
            for error in profile.errors.keys() {
                if !ERRORS.contains(&error.as_str()) {
                    return Err(GenError::Invalid {
                        path,
                        message: format!(
                            "unknown error {error}; the errors are {}",
                            ERRORS.join(", ")
                        ),
                    });
                }
            }
            profiles.insert(plan.profile.clone(), profile);
        }
        Ok(profiles)
    }
}
