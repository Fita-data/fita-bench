use std::collections::BTreeMap;
use std::collections::HashMap;

use fita_bench_run::{check, Baseline, Expected, FitaVersion, Machine, RunResult, Timings};
use fita_bench_score::{score_groups, Trap};

/// A result of `small` where `joined` puts entities E1 and E2 together.
fn result(joined: bool) -> RunResult {
    let truth: Vec<(String, String)> = [("a", "E1"), ("b", "E1"), ("c", "E2"), ("d", "E2")]
        .iter()
        .map(|(record, entity)| (format!("erp/{record}"), entity.to_string()))
        .collect();
    let groups: HashMap<String, String> = [
        ("a", "1"),
        ("b", "1"),
        ("c", if joined { "1" } else { "2" }),
        ("d", "2"),
    ]
    .iter()
    .map(|(record, group)| (format!("erp/{record}"), group.to_string()))
    .collect();
    let traps = [Trap {
        kind: "name_collisions".into(),
        left_entity: "E1".into(),
        right_entity: "E2".into(),
    }];
    RunResult {
        schema_version: 1,
        tool: "fita".into(),
        tool_version: None,
        fita: FitaVersion {
            version: "0.1.0".into(),
            ..FitaVersion::default()
        },
        gen_version: 1,
        dataset: "small".into(),
        seed: 42,
        cached: true,
        machine: Machine::default(),
        seconds: Timings::default(),
        run_peak_memory_bytes: None,
        peak_memory_bytes: None,
        score: score_groups(&truth, &groups, &traps, &[]),
    }
}

fn baseline_of(result: &RunResult) -> Baseline {
    Baseline {
        schema_version: 1,
        datasets: BTreeMap::from([(result.dataset.clone(), Expected::of(result))]),
    }
}

#[test]
fn the_same_numbers_pass() {
    let result = result(false);
    assert_eq!(check(&result, &baseline_of(&result)), Vec::<String>::new());
}

#[test]
fn a_drop_of_more_than_half_a_point_fails() {
    let good = result(false);
    let mut baseline = baseline_of(&good);
    let f1 = good.score.unreviewed.pairs.f1;
    baseline.datasets.get_mut("small").unwrap().f1 = f1 + 0.004;
    assert!(check(&good, &baseline).is_empty(), "0.4 points is allowed");
    baseline.datasets.get_mut("small").unwrap().f1 = f1 + 0.006;
    let problems = check(&good, &baseline);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].starts_with("pair F1 dropped from"),
        "{problems:?}"
    );
}

#[test]
fn any_trap_pair_joined_fails() {
    let baseline = baseline_of(&result(false));
    let problems = check(&result(true), &baseline);
    assert!(
        problems
            .iter()
            .any(|problem| problem == "1 trap pairs joined (name_collisions 1)"),
        "{problems:?}"
    );
}

#[test]
fn a_baseline_of_another_generator_or_dataset_is_refused() {
    let result = result(false);
    let mut baseline = baseline_of(&result);
    baseline.datasets.get_mut("small").unwrap().gen_version = 2;
    assert!(check(&result, &baseline)[0].contains("take the baseline again"));
    baseline.datasets.clear();
    assert!(check(&result, &baseline)[0].contains("has no dataset small"));
}

#[test]
fn the_baseline_rounds_to_four_decimals() {
    let result = result(false);
    let expected = Expected::of(&result);
    assert_eq!(
        expected.f1,
        (result.score.unreviewed.pairs.f1 * 10_000.0).round() / 10_000.0
    );
    assert_eq!(expected.trap_pairs_joined, 0);
    assert_eq!(expected.fita_version, "0.1.0");
}
