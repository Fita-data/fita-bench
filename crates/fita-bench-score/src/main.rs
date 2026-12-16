//! `fita-bench-score`: scores a grouping against the truth of a dataset.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, ValueEnum};
use fita_bench_score::{score, table, Inputs};

/// Scores the groups a tool made against the truth of a dataset.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// `truth.csv` of the dataset.
    #[arg(long)]
    truth: PathBuf,
    /// The groups: CSV with `source`, `source_id` and `cluster_id` or
    /// `master_id`, such as the crossref of `fita export --format dbt --csv`.
    #[arg(long)]
    predicted: PathBuf,
    /// `traps.csv` of the dataset, to count trap pairs joined.
    #[arg(long)]
    traps: Option<PathBuf>,
    /// Pairs left for review: CSV with `left` and `right` as
    /// `source/source_id`.
    #[arg(long)]
    review: Option<PathBuf>,
    /// Text table or JSON.
    #[arg(long, value_enum, default_value_t = Output::Text)]
    output: Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Output {
    Text,
    Json,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let score = score(&Inputs {
        truth: args.truth,
        predicted: args.predicted,
        traps: args.traps,
        review: args.review,
    })?;
    match args.output {
        Output::Text => print!("{}", table(&score)),
        Output::Json => println!("{}", serde_json::to_string_pretty(&score)?),
    }
    Ok(())
}
