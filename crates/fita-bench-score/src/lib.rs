//! Scorer of the Fita benchmark: compares the groups a tool made with the
//! truth of the generator.
//!
//! The input is plain CSV, `source,source_id,cluster_id` (or `master_id`,
//! as `fita export --format dbt --csv` writes it), so any tool can be scored
//! with the same code. The metrics are defined in `docs/DESIGN.md`.

mod metrics;
mod read;
mod text;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use metrics::{BCubed, Metrics, Pairs};
pub use text::table;

/// Version of the JSON written by [`score`].
pub const SCHEMA_VERSION: u32 = 1;

/// Errors of the scorer.
#[derive(Debug, thiserror::Error)]
pub enum ScoreError {
    /// A file could not be read.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// What failed.
        source: std::io::Error,
    },
    /// A file does not have the expected columns or values.
    #[error("{}: {message}", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        message: String,
    },
}

/// Where a record is: in which truth entity and which predicted group.
#[derive(Debug, Clone, Default)]
pub struct Assignment {
    /// Record keys, `source/source_id`, in the order of the truth.
    pub records: Vec<String>,
    /// Entity of each record, as an index.
    pub entity: Vec<u32>,
    /// Predicted group of each record, as an index.
    pub cluster: Vec<u32>,
}

/// A trap: two entities that must stay apart.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Trap {
    /// `name_collisions` or `shared_contacts`.
    pub kind: String,
    /// One entity.
    pub left_entity: String,
    /// The other.
    pub right_entity: String,
}

/// A pair left for review, by record key (`source/source_id`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewPair {
    /// One record.
    pub left: String,
    /// The other.
    pub right: String,
}

/// Inputs of [`score`].
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    /// `truth.csv`.
    pub truth: PathBuf,
    /// The predicted groups.
    pub predicted: PathBuf,
    /// `traps.csv`, if any.
    pub traps: Option<PathBuf>,
    /// The pairs left for review, if any: CSV with `left,right`.
    pub review: Option<PathBuf>,
}

/// Trap pairs joined by mistake.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrapCounts {
    /// Trap pairs in the dataset, by kind.
    pub pairs: std::collections::BTreeMap<String, usize>,
    /// Trap pairs joined, by kind.
    pub joined: std::collections::BTreeMap<String, usize>,
    /// Every trap pair joined.
    pub total_joined: usize,
}

/// What review leaves to people.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReviewCounts {
    /// Pairs left for review.
    pub pairs: usize,
    /// Of them, pairs of the same entity.
    pub same_entity: usize,
    /// Records in at least one pair.
    pub records: usize,
    /// Share of all records in at least one pair.
    pub record_share: f64,
}

/// The score of a prediction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Score {
    /// Version of this JSON.
    pub schema_version: u32,
    /// Records of the truth.
    pub records: usize,
    /// Entities of the truth.
    pub entities: usize,
    /// Predicted groups.
    pub clusters: usize,
    /// Records of the truth the prediction leaves out; they count as
    /// groups of one.
    pub missing_records: usize,
    /// Records of the prediction that are not in the truth; ignored.
    pub unknown_records: usize,
    /// Metrics with review pairs left apart, as if nobody reviewed them.
    pub unreviewed: Metrics,
    /// Metrics as if every review pair were decided right; equal to
    /// `unreviewed` without review pairs.
    pub perfect_review: Metrics,
    /// Trap pairs joined by mistake, without review.
    pub traps: TrapCounts,
    /// Pairs left for review.
    pub review: ReviewCounts,
}

/// Scores `inputs`.
pub fn score(inputs: &Inputs) -> Result<Score, ScoreError> {
    let truth = read::truth(&inputs.truth)?;
    let predicted = read::predicted(&inputs.predicted)?;
    let traps = match &inputs.traps {
        Some(path) => read::traps(path)?,
        None => Vec::new(),
    };
    let review = match &inputs.review {
        Some(path) => read::review(path)?,
        None => Vec::new(),
    };
    Ok(score_groups(&truth, &predicted, &traps, &review))
}

/// Scores `predicted` (record key → group) against `truth` (record key →
/// entity, in order).
pub fn score_groups(
    truth: &[(String, String)],
    predicted: &HashMap<String, String>,
    traps: &[Trap],
    review: &[ReviewPair],
) -> Score {
    let mut assignment = Assignment::default();
    let mut entity_index: HashMap<&str, u32> = HashMap::new();
    let mut cluster_index: HashMap<&str, u32> = HashMap::new();
    let mut missing = 0;
    let mut clusters_seen = 0u32;
    for (record, entity) in truth {
        let next = entity_index.len() as u32;
        let entity = *entity_index.entry(entity.as_str()).or_insert(next);
        let cluster = match predicted.get(record) {
            Some(cluster) => {
                let next = clusters_seen;
                *cluster_index.entry(cluster.as_str()).or_insert_with(|| {
                    clusters_seen += 1;
                    next
                })
            }
            None => {
                // A record the tool left out is a group of its own.
                missing += 1;
                clusters_seen += 1;
                clusters_seen - 1
            }
        };
        assignment.records.push(record.clone());
        assignment.entity.push(entity);
        assignment.cluster.push(cluster);
    }
    let known: std::collections::HashSet<&str> = truth.iter().map(|(r, _)| r.as_str()).collect();
    let unknown = predicted
        .keys()
        .filter(|key| !known.contains(key.as_str()))
        .count();

    let unreviewed = metrics::compute(&assignment.entity, &assignment.cluster);
    let record_index: HashMap<&str, usize> = assignment
        .records
        .iter()
        .enumerate()
        .map(|(index, key)| (key.as_str(), index))
        .collect();
    let mut in_review = std::collections::HashSet::new();
    let mut same_entity = 0;
    let mut joins = Vec::new();
    for pair in review {
        let (Some(&left), Some(&right)) = (
            record_index.get(pair.left.as_str()),
            record_index.get(pair.right.as_str()),
        ) else {
            continue;
        };
        in_review.insert(left);
        in_review.insert(right);
        if assignment.entity[left] == assignment.entity[right] {
            same_entity += 1;
            joins.push((left, right));
        }
    }
    let perfect = if joins.is_empty() {
        unreviewed.clone()
    } else {
        let clusters = metrics::join(&assignment.cluster, &joins);
        metrics::compute(&assignment.entity, &clusters)
    };

    let trap_counts = count_traps(&assignment, &entity_index, traps);
    Score {
        schema_version: SCHEMA_VERSION,
        records: assignment.records.len(),
        entities: entity_index.len(),
        clusters: distinct(&assignment.cluster),
        missing_records: missing,
        unknown_records: unknown,
        unreviewed,
        perfect_review: perfect,
        traps: trap_counts,
        review: ReviewCounts {
            pairs: review.len(),
            same_entity,
            records: in_review.len(),
            record_share: if truth.is_empty() {
                0.0
            } else {
                in_review.len() as f64 / truth.len() as f64
            },
        },
    }
}

fn distinct(values: &[u32]) -> usize {
    values
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len()
}

fn count_traps(
    assignment: &Assignment,
    entities: &HashMap<&str, u32>,
    traps: &[Trap],
) -> TrapCounts {
    let mut clusters_of: HashMap<u32, std::collections::HashSet<u32>> = HashMap::new();
    for (entity, cluster) in assignment.entity.iter().zip(&assignment.cluster) {
        clusters_of.entry(*entity).or_default().insert(*cluster);
    }
    let mut counts = TrapCounts::default();
    for trap in traps {
        *counts.pairs.entry(trap.kind.clone()).or_default() += 1;
        let joined = match (
            entities.get(trap.left_entity.as_str()),
            entities.get(trap.right_entity.as_str()),
        ) {
            (Some(left), Some(right)) => match (clusters_of.get(left), clusters_of.get(right)) {
                (Some(left), Some(right)) => !left.is_disjoint(right),
                _ => false,
            },
            _ => false,
        };
        let entry = counts.joined.entry(trap.kind.clone()).or_default();
        if joined {
            *entry += 1;
            counts.total_joined += 1;
        }
    }
    counts
}

/// Reads the files of [`Inputs`] and scores them; a shortcut for tools.
pub fn score_files(
    truth: &Path,
    predicted: &Path,
    traps: Option<&Path>,
    review: Option<&Path>,
) -> Result<Score, ScoreError> {
    score(&Inputs {
        truth: truth.to_path_buf(),
        predicted: predicted.to_path_buf(),
        traps: traps.map(Path::to_path_buf),
        review: review.map(Path::to_path_buf),
    })
}

pub use read::{predicted as read_predicted, review as read_review, truth as read_truth};
