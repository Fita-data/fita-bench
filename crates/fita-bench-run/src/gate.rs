//! The gate of fita's CI: a result against `bench/baseline.json`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::RunResult;

/// Largest drop of pair F1 allowed, in points of F1 (0.5 points).
pub const MAX_F1_DROP: f64 = 0.005;

/// The numbers a dataset must keep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expected {
    /// Seed of the dataset.
    pub seed: u64,
    /// Version of the generator.
    pub gen_version: u32,
    /// Pair precision, for reference.
    pub precision: f64,
    /// Pair recall, for reference.
    pub recall: f64,
    /// Pair F1, which may not drop more than [`MAX_F1_DROP`].
    pub f1: f64,
    /// Trap pairs joined, which must stay 0.
    pub trap_pairs_joined: usize,
    /// fita version the baseline was taken with.
    pub fita_version: String,
}

/// `bench/baseline.json` of fita: the expected numbers by dataset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Baseline {
    /// Version of this JSON.
    pub schema_version: u32,
    /// By dataset name.
    pub datasets: BTreeMap<String, Expected>,
}

impl Expected {
    /// The numbers of `result`.
    pub fn of(result: &RunResult) -> Self {
        let pairs = &result.score.unreviewed.pairs;
        Self {
            seed: result.seed,
            gen_version: result.gen_version,
            precision: round(pairs.precision),
            recall: round(pairs.recall),
            f1: round(pairs.f1),
            trap_pairs_joined: result.score.traps.total_joined,
            fita_version: result.fita.version.clone(),
        }
    }
}

fn round(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

/// Checks `result` against `baseline`: the problems found, empty when it
/// passes.
pub fn check(result: &RunResult, baseline: &Baseline) -> Vec<String> {
    let Some(expected) = baseline.datasets.get(&result.dataset) else {
        return vec![format!(
            "the baseline has no dataset {}; add it with fita-bench baseline",
            result.dataset
        )];
    };
    let mut problems = Vec::new();
    if expected.seed != result.seed || expected.gen_version != result.gen_version {
        problems.push(format!(
            "the baseline of {} is for seed {} and generator {}, the result for seed {} and generator {}; take the baseline again",
            result.dataset, expected.seed, expected.gen_version, result.seed, result.gen_version
        ));
        return problems;
    }
    let f1 = result.score.unreviewed.pairs.f1;
    if expected.f1 - f1 > MAX_F1_DROP + 1e-9 {
        problems.push(format!(
            "pair F1 dropped from {:.4} to {f1:.4}, more than {:.1} points",
            expected.f1,
            MAX_F1_DROP * 100.0
        ));
    }
    if result.score.traps.total_joined > 0 {
        let kinds: Vec<String> = result
            .score
            .traps
            .joined
            .iter()
            .filter(|(_, joined)| **joined > 0)
            .map(|(kind, joined)| format!("{kind} {joined}"))
            .collect();
        problems.push(format!(
            "{} trap pairs joined ({})",
            result.score.traps.total_joined,
            kinds.join(", ")
        ));
    }
    problems
}
