//! `fita-bench`: runs the Fita benchmark.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use fita_bench_run::{
    check, default_cache, measure, run, summary, write_result, Baseline, Expected, Options,
    RunResult, Splink,
};

/// Runs the Fita benchmark: generates a dataset, runs fita on it with the
/// starting rules and scores the groups against the truth.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run fita on a dataset and write the result.
    Run(RunArgs),
    /// Fail when a result's pair F1 dropped more than 0.5 points from the
    /// baseline, or when it joined any trap pair.
    Check(CheckArgs),
    /// Write a baseline from results, replacing the datasets they have.
    Baseline(BaselineArgs),
    /// Run a command and write its time and peak memory as JSON.
    #[command(hide = true)]
    Measure(MeasureArgs),
}

#[derive(Debug, clap::Args)]
struct MeasureArgs {
    /// Where to write the measure.
    #[arg(long)]
    out: PathBuf,
    /// The command.
    #[arg(last = true, required = true)]
    command: Vec<std::ffi::OsString>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Tool {
    Splink,
}

#[derive(Debug, clap::Args)]
struct CheckArgs {
    /// A result written by fita-bench run.
    #[arg(long)]
    result: PathBuf,
    /// The baseline, such as fita's bench/baseline.json.
    #[arg(long)]
    baseline: PathBuf,
}

#[derive(Debug, clap::Args)]
struct BaselineArgs {
    /// Results written by fita-bench run; repeat for several datasets.
    #[arg(long = "result", required = true)]
    results: Vec<PathBuf>,
    /// The baseline file to write; datasets it has and the results do not
    /// are kept.
    #[arg(long)]
    out: PathBuf,
}

fn read_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Result<T> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))
}

#[derive(Debug, clap::Args)]
struct RunArgs {
    /// Dataset: small, medium, large or xlarge.
    #[arg(long)]
    dataset: String,
    /// Seed; the dataset's own when left out.
    #[arg(long)]
    seed: Option<u64>,
    /// The fita binary.
    #[arg(long, env = "FITA_BIN", default_value = "fita")]
    fita: PathBuf,
    /// Folder with datasets/, profiles/ and projects/.
    #[arg(long, default_value = ".")]
    root: PathBuf,
    /// Folder for generated datasets.
    #[arg(long)]
    cache: Option<PathBuf>,
    /// Folder for the project and exports, kept after the run. A temporary
    /// one when left out.
    #[arg(long)]
    work: Option<PathBuf>,
    /// Folder the result goes to, under the fita version.
    #[arg(long, default_value = "results")]
    results: PathBuf,
    /// Also run another tool on the same dataset and score it the same way.
    #[arg(long, value_enum)]
    compare: Vec<Tool>,
    /// Python with comparisons/splink/requirements.txt installed.
    #[arg(long, env = "FITA_BENCH_PYTHON", default_value = "python3")]
    python: PathBuf,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Run(args) => run_command(args),
        Command::Measure(args) => {
            let measured = measure(&args.command)?;
            std::fs::write(&args.out, serde_json::to_string_pretty(&measured)?)
                .with_context(|| format!("writing {}", args.out.display()))?;
            if !measured.success {
                bail!("the command failed");
            }
            Ok(())
        }
        Command::Check(args) => {
            let result: RunResult = read_json(&args.result)?;
            let baseline: Baseline = read_json(&args.baseline)?;
            let problems = check(&result, &baseline);
            println!("{}", summary(&result));
            if !problems.is_empty() {
                bail!("{}", problems.join("\n"));
            }
            println!("{}: within the baseline", result.dataset);
            Ok(())
        }
        Command::Baseline(args) => {
            let mut baseline = if args.out.is_file() {
                read_json(&args.out)?
            } else {
                Baseline {
                    schema_version: 1,
                    datasets: Default::default(),
                }
            };
            for path in &args.results {
                let result: RunResult = read_json(path)?;
                baseline
                    .datasets
                    .insert(result.dataset.clone(), Expected::of(&result));
            }
            let mut text = serde_json::to_string_pretty(&baseline)?;
            text.push('\n');
            std::fs::write(&args.out, text)
                .with_context(|| format!("writing {}", args.out.display()))?;
            println!("baseline: {}", args.out.display());
            Ok(())
        }
    }
}

fn run_command(args: RunArgs) -> Result<()> {
    let splink = if args.compare.contains(&Tool::Splink) {
        Some(Splink {
            python: args.python,
            runner: std::env::current_exe().context("finding fita-bench itself")?,
        })
    } else {
        None
    };
    let results = run(&Options {
        dataset: args.dataset,
        seed: args.seed,
        root: args.root,
        fita: args.fita,
        cache: args.cache.unwrap_or_else(default_cache),
        work: args.work,
        splink,
    })?;
    for result in &results {
        let path = write_result(&args.results, result)?;
        println!("{}", summary(result));
        println!("result: {}", path.display());
    }
    Ok(())
}
