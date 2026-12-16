//! Small cases worked out by hand. Truth of the first: a, b, c are E1;
//! d, e are E2; f is E3. Prediction: {a, b}, {c, d, e}, {f}.

use std::collections::HashMap;
use std::path::Path;

use fita_bench_score::{score, score_groups, table, Inputs, ReviewPair, Trap};

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{actual} is not {expected}"
    );
}

fn truth(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter()
        .map(|(record, entity)| (format!("erp/{record}"), entity.to_string()))
        .collect()
}

fn groups(rows: &[(&str, &str)]) -> HashMap<String, String> {
    rows.iter()
        .map(|(record, group)| (format!("erp/{record}"), group.to_string()))
        .collect()
}

fn first_case() -> (Vec<(String, String)>, HashMap<String, String>) {
    (
        truth(&[
            ("a", "E1"),
            ("b", "E1"),
            ("c", "E1"),
            ("d", "E2"),
            ("e", "E2"),
            ("f", "E3"),
        ]),
        groups(&[
            ("a", "X"),
            ("b", "X"),
            ("c", "Y"),
            ("d", "Y"),
            ("e", "Y"),
            ("f", "Z"),
        ]),
    )
}

fn trap(kind: &str, left: &str, right: &str) -> Trap {
    Trap {
        kind: kind.into(),
        left_entity: left.into(),
        right_entity: right.into(),
    }
}

fn pair(left: &str, right: &str) -> ReviewPair {
    ReviewPair {
        left: format!("erp/{left}"),
        right: format!("erp/{right}"),
    }
}

#[test]
fn pair_metrics_count_pairs_in_the_same_group() {
    let (truth, predicted) = first_case();
    let score = score_groups(&truth, &predicted, &[], &[]);
    let pairs = &score.unreviewed.pairs;
    // Same entity: ab ac bc de. Together: ab cd ce de. Both: ab de.
    assert_eq!(
        (pairs.true_positives, pairs.predicted, pairs.actual),
        (2, 4, 4)
    );
    close(pairs.precision, 0.5);
    close(pairs.recall, 0.5);
    close(pairs.f1, 0.5);
}

#[test]
fn bcubed_averages_over_records() {
    let (truth, predicted) = first_case();
    let score = score_groups(&truth, &predicted, &[], &[]);
    // Precision per record: a, b 2/2; c 1/3; d, e 2/3; f 1 → 14/3 over 6.
    close(score.unreviewed.bcubed.precision, 7.0 / 9.0);
    // Recall per record: a, b 2/3; c 1/3; d, e 2/2; f 1 → 14/3 over 6.
    close(score.unreviewed.bcubed.recall, 7.0 / 9.0);
    close(score.unreviewed.bcubed.f1, 7.0 / 9.0);
}

#[test]
fn cluster_metrics_count_exact_entities_splits_and_merges() {
    let (truth, predicted) = first_case();
    let score = score_groups(&truth, &predicted, &[], &[]);
    assert_eq!((score.records, score.entities, score.clusters), (6, 3, 3));
    close(score.unreviewed.exact_entities, 1.0 / 3.0);
    assert_eq!(score.unreviewed.splits, 1);
    assert_eq!(score.unreviewed.merges, 1);
    // 15 pairs in all; expected index 4 · 4 / 15; maximum 4.
    close(score.unreviewed.ari, 7.0 / 22.0);
}

#[test]
fn a_perfect_grouping_scores_one() {
    let (truth, _) = first_case();
    let predicted = groups(&[
        ("a", "1"),
        ("b", "1"),
        ("c", "1"),
        ("d", "2"),
        ("e", "2"),
        ("f", "3"),
    ]);
    let score = score_groups(&truth, &predicted, &[], &[]);
    let metrics = &score.unreviewed;
    for value in [
        metrics.pairs.precision,
        metrics.pairs.recall,
        metrics.bcubed.f1,
        metrics.exact_entities,
        metrics.ari,
    ] {
        close(value, 1.0);
    }
    assert_eq!((metrics.splits, metrics.merges), (0, 0));
}

#[test]
fn groups_of_one_have_full_precision_and_no_recall() {
    let (truth, _) = first_case();
    let predicted = groups(&[
        ("a", "1"),
        ("b", "2"),
        ("c", "3"),
        ("d", "4"),
        ("e", "5"),
        ("f", "6"),
    ]);
    let metrics = score_groups(&truth, &predicted, &[], &[]).unreviewed;
    close(metrics.pairs.precision, 1.0);
    close(metrics.pairs.recall, 0.0);
    close(metrics.pairs.f1, 0.0);
    close(metrics.ari, 0.0);
    assert_eq!(metrics.splits, 3);
}

#[test]
fn records_left_out_are_groups_of_one_and_extra_records_are_ignored() {
    let (truth, mut predicted) = first_case();
    predicted.remove("erp/b");
    predicted.insert("erp/zz".into(), "X".into());
    let score = score_groups(&truth, &predicted, &[], &[]);
    assert_eq!((score.missing_records, score.unknown_records), (1, 1));
    // Together now: cd ce de. Same entity among them: de.
    let pairs = &score.unreviewed.pairs;
    assert_eq!((pairs.true_positives, pairs.predicted), (1, 3));
}

#[test]
fn traps_count_entity_pairs_that_share_a_group() {
    let (truth, predicted) = first_case();
    let traps = [
        trap("name_collisions", "E1", "E2"),
        trap("shared_contacts", "E2", "E3"),
        trap("shared_contacts", "E1", "E9"),
    ];
    let score = score_groups(&truth, &predicted, &traps, &[]);
    assert_eq!(score.traps.total_joined, 1);
    assert_eq!(score.traps.joined["name_collisions"], 1);
    assert_eq!(score.traps.joined["shared_contacts"], 0);
    assert_eq!(score.traps.pairs["shared_contacts"], 2);
}

#[test]
fn perfect_review_joins_only_the_pairs_of_the_same_entity() {
    let (truth, predicted) = first_case();
    // a–c is right (both E1), c–d is wrong (E1 and E2).
    let review = [pair("a", "c"), pair("c", "d")];
    let score = score_groups(&truth, &predicted, &[], &review);
    assert_eq!(
        score.unreviewed,
        score_groups(&truth, &predicted, &[], &[]).unreviewed
    );
    // After joining {a, b} with {c, d, e}: 10 pairs together, 4 right.
    let pairs = &score.perfect_review.pairs;
    assert_eq!((pairs.true_positives, pairs.predicted), (4, 10));
    close(pairs.precision, 0.4);
    close(pairs.recall, 1.0);
    assert_eq!(score.review.pairs, 2);
    assert_eq!(score.review.same_entity, 1);
    assert_eq!(score.review.records, 3);
    close(score.review.record_share, 0.5);
}

fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn files_from_fita_are_read_with_master_id() {
    let dir = tempfile::tempdir().unwrap();
    let inputs = Inputs {
        truth: write(
            dir.path(),
            "truth.csv",
            "source,source_id,entity_id\nerp,1,E1\ncrm,CRM-1,E1\ncrm,CRM-2,E2\n",
        ),
        predicted: write(
            dir.path(),
            "customers_crossref.csv",
            "source,source_id,master_id,valid_from,valid_to\nerp,1,cus_1,,\ncrm,CRM-1,cus_1,,\ncrm,CRM-2,cus_2,,\n",
        ),
        traps: Some(write(
            dir.path(),
            "traps.csv",
            "kind,left_entity,right_entity\nname_collisions,E1,E2\n",
        )),
        review: Some(write(dir.path(), "review.csv", "left,right\ncrm/CRM-1,crm/CRM-2\n")),
    };
    let score = score(&inputs).unwrap();
    close(score.unreviewed.pairs.f1, 1.0);
    assert_eq!(score.traps.total_joined, 0);
    assert_eq!(score.review.same_entity, 0);

    let json = serde_json::to_value(&score).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["unreviewed"]["pairs"]["true_positives"], 1);
    let text = table(&score);
    assert!(text.contains("pair precision"), "{text}");
    assert!(
        text.contains("trap name_collisions: 0 of 1 pairs joined"),
        "{text}"
    );
}

#[test]
fn a_record_in_two_groups_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let inputs = Inputs {
        truth: write(
            dir.path(),
            "truth.csv",
            "source,source_id,entity_id\nerp,1,E1\n",
        ),
        predicted: write(
            dir.path(),
            "groups.csv",
            "source,source_id,cluster_id\nerp,1,A\nerp,1,B\n",
        ),
        ..Inputs::default()
    };
    let error = score(&inputs).unwrap_err().to_string();
    assert!(error.contains("erp/1 is in two groups"), "{error}");

    let inputs = Inputs {
        predicted: write(dir.path(), "bad.csv", "source,id,group\nerp,1,A\n"),
        ..inputs
    };
    let error = score(&inputs).unwrap_err().to_string();
    assert!(error.contains("needs a column source_id"), "{error}");
}
