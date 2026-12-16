//! The metrics, from the table of how many records of each entity fell
//! into each predicted group. Definitions in `docs/DESIGN.md`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Metrics over pairs of records in the same group.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Pairs {
    /// Of the pairs put together, the share that are the same entity.
    pub precision: f64,
    /// Of the pairs of the same entity, the share put together.
    pub recall: f64,
    /// Harmonic mean of both.
    pub f1: f64,
    /// Pairs put together that are the same entity.
    pub true_positives: u64,
    /// Pairs put together.
    pub predicted: u64,
    /// Pairs of the same entity.
    pub actual: u64,
}

/// B-cubed metrics: per record, then averaged.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BCubed {
    /// Average share of a record's group that is its entity.
    pub precision: f64,
    /// Average share of a record's entity that is in its group.
    pub recall: f64,
    /// Harmonic mean of both.
    pub f1: f64,
}

/// Every metric of one grouping.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Metrics {
    /// Over pairs.
    pub pairs: Pairs,
    /// B-cubed.
    pub bcubed: BCubed,
    /// Share of entities whose records form exactly one group.
    pub exact_entities: f64,
    /// Adjusted Rand index.
    pub ari: f64,
    /// Extra groups entities were split into: for each entity, its groups
    /// minus one.
    pub splits: u64,
    /// Extra entities groups merged: for each group, its entities minus
    /// one.
    pub merges: u64,
}

fn pairs_of(n: u64) -> u64 {
    n * n.saturating_sub(1) / 2
}

fn ratio(part: f64, whole: f64) -> f64 {
    if whole == 0.0 {
        1.0
    } else {
        part / whole
    }
}

fn harmonic(precision: f64, recall: f64) -> f64 {
    if precision + recall == 0.0 {
        0.0
    } else {
        2.0 * precision * recall / (precision + recall)
    }
}

/// The metrics of `clusters` against `entities`, both one index per record.
pub fn compute(entities: &[u32], clusters: &[u32]) -> Metrics {
    let records = entities.len() as u64;
    let mut cells: HashMap<(u32, u32), u64> = HashMap::new();
    let mut entity_sizes: HashMap<u32, u64> = HashMap::new();
    let mut cluster_sizes: HashMap<u32, u64> = HashMap::new();
    for (&entity, &cluster) in entities.iter().zip(clusters) {
        *cells.entry((entity, cluster)).or_default() += 1;
        *entity_sizes.entry(entity).or_default() += 1;
        *cluster_sizes.entry(cluster).or_default() += 1;
    }

    let true_positives: u64 = cells.values().map(|&n| pairs_of(n)).sum();
    let predicted: u64 = cluster_sizes.values().map(|&n| pairs_of(n)).sum();
    let actual: u64 = entity_sizes.values().map(|&n| pairs_of(n)).sum();
    let precision = ratio(true_positives as f64, predicted as f64);
    let recall = ratio(true_positives as f64, actual as f64);

    let mut bcubed_precision = 0.0;
    let mut bcubed_recall = 0.0;
    let mut groups_of_entity: HashMap<u32, u64> = HashMap::new();
    let mut entities_of_group: HashMap<u32, u64> = HashMap::new();
    let mut exact = 0u64;
    // In a fixed order, so the sums are the same to the last bit every run.
    let mut cells: Vec<((u32, u32), u64)> = cells.into_iter().collect();
    cells.sort_unstable();
    for &((entity, cluster), n) in &cells {
        let n = n as f64;
        bcubed_precision += n * n / cluster_sizes[&cluster] as f64;
        bcubed_recall += n * n / entity_sizes[&entity] as f64;
        *groups_of_entity.entry(entity).or_default() += 1;
        *entities_of_group.entry(cluster).or_default() += 1;
        if n as u64 == entity_sizes[&entity] && n as u64 == cluster_sizes[&cluster] {
            exact += 1;
        }
    }
    let (bcubed_precision, bcubed_recall) = if records == 0 {
        (1.0, 1.0)
    } else {
        (
            bcubed_precision / records as f64,
            bcubed_recall / records as f64,
        )
    };

    // Adjusted Rand index, from the pair counts above.
    let all_pairs = pairs_of(records) as f64;
    let expected = if all_pairs == 0.0 {
        0.0
    } else {
        predicted as f64 * actual as f64 / all_pairs
    };
    let maximum = (predicted as f64 + actual as f64) / 2.0;
    let ari = if maximum == expected {
        1.0
    } else {
        (true_positives as f64 - expected) / (maximum - expected)
    };

    Metrics {
        pairs: Pairs {
            precision,
            recall,
            f1: harmonic(precision, recall),
            true_positives,
            predicted,
            actual,
        },
        bcubed: BCubed {
            precision: bcubed_precision,
            recall: bcubed_recall,
            f1: harmonic(bcubed_precision, bcubed_recall),
        },
        exact_entities: ratio(exact as f64, entity_sizes.len() as f64),
        ari,
        splits: groups_of_entity.values().map(|n| n - 1).sum(),
        merges: entities_of_group.values().map(|n| n - 1).sum(),
    }
}

fn root(parents: &mut [u32], mut at: u32) -> u32 {
    while parents[at as usize] != at {
        let up = parents[parents[at as usize] as usize];
        parents[at as usize] = up;
        at = up;
    }
    at
}

/// The groups after joining the groups of each pair of records in `joins`.
pub fn join(clusters: &[u32], joins: &[(usize, usize)]) -> Vec<u32> {
    let size = clusters.iter().max().map_or(0, |&max| max as usize + 1);
    let mut parents: Vec<u32> = (0..size as u32).collect();
    for &(left, right) in joins {
        let left = root(&mut parents, clusters[left]);
        let right = root(&mut parents, clusters[right]);
        if left != right {
            parents[left.max(right) as usize] = left.min(right);
        }
    }
    clusters
        .iter()
        .map(|&cluster| root(&mut parents, cluster))
        .collect()
}
