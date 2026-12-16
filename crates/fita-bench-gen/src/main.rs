//! `fita-bench-gen`: writes a dataset of the benchmark.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::Parser;
use fita_bench_gen::{generate, Dataset, Profile};

/// Writes a dataset of the Fita benchmark: one file per source, the truth
/// and the traps.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Dataset, a file of `datasets/`: small, medium, large or xlarge.
    #[arg(long)]
    dataset: String,
    /// Seed; the dataset's own when left out.
    #[arg(long)]
    seed: Option<u64>,
    /// Folder to write to.
    #[arg(long)]
    out: PathBuf,
    /// Folder with `datasets/` and `profiles/`.
    #[arg(long, default_value = ".")]
    root: PathBuf,
    /// A profile file that replaces the profile of the same name.
    #[arg(long = "profile")]
    profiles: Vec<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let dataset = Dataset::load(&args.root, &args.dataset)?;
    let mut profiles = dataset.profiles(&args.root)?;
    for path in &args.profiles {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let profile: Profile =
            serde_saphyr::from_str(&text).with_context(|| format!("reading {}", path.display()))?;
        if !profiles.contains_key(&profile.name) {
            bail!(
                "{}: the dataset uses no profile named {}",
                path.display(),
                profile.name
            );
        }
        profiles.insert(profile.name.clone(), profile);
    }
    let seed = args.seed.unwrap_or(dataset.seed);
    let summary = generate(&dataset, &profiles, seed, &args.out)?;
    let records: usize = summary.records.values().sum();
    println!(
        "{}: {} records of {} entities in {}",
        summary.dataset,
        records,
        summary.entities,
        args.out.display()
    );
    Ok(())
}
