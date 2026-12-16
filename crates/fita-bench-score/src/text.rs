//! The score as a text table.

use crate::{Metrics, Score};

fn row(out: &mut String, label: &str, unreviewed: String, perfect: String) {
    out.push_str(&format!("{label:<28} {unreviewed:>12} {perfect:>15}\n"));
}

/// One line of the table: its label and how to show it from the metrics.
type Line = (&'static str, fn(&Metrics) -> String);

fn share(value: f64) -> String {
    format!("{value:.4}")
}

/// The score as a table: one column without review, one with perfect
/// review, then traps and review.
pub fn table(score: &Score) -> String {
    let mut out = format!(
        "{} records, {} entities, {} groups",
        score.records, score.entities, score.clusters
    );
    if score.missing_records > 0 {
        out.push_str(&format!(
            ", {} records missing from the prediction",
            score.missing_records
        ));
    }
    out.push_str("\n\n");
    row(&mut out, "", "unreviewed".into(), "perfect review".into());
    let lines: [Line; 11] = [
        ("pair precision", |m| share(m.pairs.precision)),
        ("pair recall", |m| share(m.pairs.recall)),
        ("pair F1", |m| share(m.pairs.f1)),
        ("B-cubed precision", |m| share(m.bcubed.precision)),
        ("B-cubed recall", |m| share(m.bcubed.recall)),
        ("B-cubed F1", |m| share(m.bcubed.f1)),
        ("entities rebuilt exactly", |m| share(m.exact_entities)),
        ("adjusted Rand index", |m| share(m.ari)),
        ("splits", |m| m.splits.to_string()),
        ("merges", |m| m.merges.to_string()),
        ("pairs put together", |m| m.pairs.predicted.to_string()),
    ];
    for (label, value) in lines {
        row(
            &mut out,
            label,
            value(&score.unreviewed),
            value(&score.perfect_review),
        );
    }
    out.push('\n');
    for (kind, pairs) in &score.traps.pairs {
        let joined = score.traps.joined.get(kind).copied().unwrap_or(0);
        out.push_str(&format!("trap {kind}: {joined} of {pairs} pairs joined\n"));
    }
    out.push_str(&format!(
        "review: {} pairs ({} of the same entity), {} records ({:.2} %)\n",
        score.review.pairs,
        score.review.same_entity,
        score.review.records,
        score.review.record_share * 100.0
    ));
    out
}
