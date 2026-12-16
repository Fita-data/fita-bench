//! Runner of the Fita benchmark: generates a dataset (or takes it from the
//! cache), makes a fita project of its sources with `fita init --from`,
//! copies the starting rules, runs fita, exports, scores, and writes the
//! result with times, memory and the machine.

pub mod compare;
mod fita;
pub mod gate;
mod machine;

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use fita_bench_gen::{Dataset, GEN_VERSION, SOURCES};
use fita_bench_score::Score;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use compare::{measure, Measured, Splink};
pub use fita::Fita;
pub use gate::{check, Baseline, Expected, MAX_F1_DROP};
pub use machine::Machine;

/// Version of the result JSON.
pub const SCHEMA_VERSION: u32 = 1;

/// The domain the benchmark project uses.
pub const DOMAIN: &str = "customers";

/// What `fita version --output json` says.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FitaVersion {
    /// Version, such as `0.1.0`.
    pub version: String,
    /// Commit it was built from.
    #[serde(default)]
    pub commit: String,
    /// Build date.
    #[serde(default)]
    pub date: String,
    /// Target triple.
    #[serde(default)]
    pub target: String,
}

/// Seconds each phase took.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Timings {
    /// Generating the dataset; 0 when it came from the cache.
    pub generate: f64,
    /// `fita init --from` with every source.
    pub init: f64,
    /// `fita run`.
    pub run: f64,
    /// `fita export --format dbt --csv`.
    pub export: f64,
    /// `fita review list`.
    pub review: f64,
    /// Scoring.
    pub score: f64,
}

/// The result of one run, written to `results/<fita version>/<dataset>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunResult {
    /// Version of this JSON.
    pub schema_version: u32,
    /// The tool that grouped the records: `fita`, or another compared.
    pub tool: String,
    /// Version of a tool other than fita.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_version: Option<String>,
    /// fita that ran.
    pub fita: FitaVersion,
    /// Version of the generator.
    pub gen_version: u32,
    /// Dataset name.
    pub dataset: String,
    /// Seed.
    pub seed: u64,
    /// Whether the dataset came from the cache.
    pub cached: bool,
    /// The machine.
    pub machine: Machine,
    /// Seconds per phase.
    pub seconds: Timings,
    /// Largest resident memory of `fita run` (and `fita init`, which is
    /// much smaller), in bytes; `None` where the system does not say.
    pub run_peak_memory_bytes: Option<u64>,
    /// Largest resident memory of every fita process, export included.
    pub peak_memory_bytes: Option<u64>,
    /// The score.
    pub score: Score,
}

/// Options of [`run`].
#[derive(Debug, Clone)]
pub struct Options {
    /// Dataset name.
    pub dataset: String,
    /// Seed; the dataset's own when `None`.
    pub seed: Option<u64>,
    /// Folder with `datasets/`, `profiles/` and `projects/`.
    pub root: PathBuf,
    /// The fita binary.
    pub fita: PathBuf,
    /// Folder for generated datasets.
    pub cache: PathBuf,
    /// Folder for the project and exports; a temporary one when `None`.
    pub work: Option<PathBuf>,
    /// Splink, to run on the same dataset after fita.
    pub splink: Option<Splink>,
}

/// The cache folder: `$XDG_CACHE_HOME/fita-bench`, else
/// `~/.cache/fita-bench`.
pub fn default_cache() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CACHE_HOME").filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir).join("fita-bench");
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .unwrap_or_else(|| ".".into());
    PathBuf::from(home).join(".cache").join("fita-bench")
}

/// The folder of a dataset in the cache: `<dataset>-<seed>-<digest>`, with
/// a digest of the generator version, the dataset and its profiles, so
/// that changing any of them generates again.
pub fn cache_dir(cache: &Path, dataset: &Dataset, root: &Path, seed: u64) -> Result<PathBuf> {
    let profiles = dataset.profiles(root)?;
    let definition = serde_json::to_vec(&(GEN_VERSION, dataset, &profiles))?;
    let digest: String = Sha256::digest(&definition)[..6]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(cache.join(format!("{}-{seed}-{digest}", dataset.name)))
}

/// Generates the dataset into `dir` unless a complete copy is there.
/// Returns whether it was there.
pub fn ensure_dataset(dataset: &Dataset, root: &Path, seed: u64, dir: &Path) -> Result<bool> {
    if dir.join("manifest.json").is_file() {
        return Ok(true);
    }
    let profiles = dataset.profiles(root)?;
    // Write next to it and rename, so an interrupted run leaves no half
    // dataset behind.
    let partial = dir.with_extension("partial");
    if partial.exists() {
        std::fs::remove_dir_all(&partial)
            .with_context(|| format!("removing {}", partial.display()))?;
    }
    fita_bench_gen::generate(dataset, &profiles, seed, &partial)?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    std::fs::rename(&partial, dir).with_context(|| format!("writing {}", dir.display()))?;
    Ok(false)
}

/// The files of a dataset's sources in `data`, in the order of the
/// generator.
pub fn source_files(data: &Path) -> Vec<PathBuf> {
    SOURCES
        .iter()
        .flat_map(|source| {
            ["csv", "xlsx"]
                .iter()
                .map(move |extension| data.join(format!("{source}.{extension}")))
        })
        .filter(|path| path.is_file())
        .collect()
}

/// Writes the pairs left for review as `left,right`.
pub fn write_review(path: &Path, pairs: &[(String, String)]) -> Result<()> {
    let mut writer = csv::Writer::from_path(path)?;
    writer.write_record(["left", "right"])?;
    for (left, right) in pairs {
        writer.write_record([left, right])?;
    }
    writer.flush()?;
    Ok(())
}

/// Runs the benchmark with `options`: the result of fita, then of each tool
/// compared.
pub fn run(options: &Options) -> Result<Vec<RunResult>> {
    let dataset = Dataset::load(&options.root, &options.dataset)?;
    let seed = options.seed.unwrap_or(dataset.seed);
    let rules = options.root.join("projects/default/rules.yaml");
    if !rules.is_file() {
        bail!("{} is missing: the starting rules", rules.display());
    }
    let fita = Fita::new(&options.fita);
    let version = fita.version()?;

    let mut seconds = Timings::default();
    let data = cache_dir(&options.cache, &dataset, &options.root, seed)?;
    let started = Instant::now();
    let cached = ensure_dataset(&dataset, &options.root, seed, &data)?;
    if !cached {
        seconds.generate = started.elapsed().as_secs_f64();
    }

    let temporary;
    let work = match &options.work {
        Some(work) => {
            if work.exists() {
                std::fs::remove_dir_all(work)
                    .with_context(|| format!("emptying {}", work.display()))?;
            }
            std::fs::create_dir_all(work)?;
            work.clone()
        }
        None => {
            temporary = tempfile::tempdir()?;
            temporary.path().to_path_buf()
        }
    };
    let project = work.join("project");

    let timed = |phase: &mut f64, step: &mut dyn FnMut() -> Result<()>| -> Result<()> {
        let started = Instant::now();
        step()?;
        *phase = started.elapsed().as_secs_f64();
        Ok(())
    };
    timed(&mut seconds.init, &mut || {
        fita.init(&project, &source_files(&data))
    })?;
    std::fs::copy(&rules, project.join("rules").join(format!("{DOMAIN}.yaml")))
        .context("copying the starting rules")?;
    timed(&mut seconds.run, &mut || fita.run(&project))?;
    let run_peak_memory_bytes = machine::children_peak_memory();
    let export = work.join("export");
    timed(&mut seconds.export, &mut || fita.export(&project, &export))?;
    let review = work.join("review.csv");
    timed(&mut seconds.review, &mut || {
        write_review(&review, &fita.review(&project)?)
    })?;
    let peak_memory_bytes = machine::children_peak_memory();

    let started = Instant::now();
    let score = fita_bench_score::score_files(
        &data.join("truth.csv"),
        &export.join(format!("{DOMAIN}_crossref.csv")),
        Some(&data.join("traps.csv")),
        Some(&review),
    )?;
    seconds.score = started.elapsed().as_secs_f64();

    let machine = Machine::detect();
    let mut results = vec![RunResult {
        schema_version: SCHEMA_VERSION,
        tool: "fita".into(),
        tool_version: None,
        fita: version.clone(),
        gen_version: GEN_VERSION,
        dataset: dataset.name.clone(),
        seed,
        cached,
        machine: machine.clone(),
        seconds: seconds.clone(),
        run_peak_memory_bytes,
        peak_memory_bytes,
        score,
    }];

    if let Some(splink) = &options.splink {
        let (groups, splink_version, measured) = splink.run(&options.root, &data, &work)?;
        let started = Instant::now();
        let score = fita_bench_score::score_files(
            &data.join("truth.csv"),
            &groups,
            Some(&data.join("traps.csv")),
            None,
        )?;
        results.push(RunResult {
            schema_version: SCHEMA_VERSION,
            tool: "splink".into(),
            tool_version: Some(splink_version),
            fita: version,
            gen_version: GEN_VERSION,
            dataset: dataset.name,
            seed,
            cached: true,
            machine,
            seconds: Timings {
                generate: seconds.generate,
                run: measured.seconds,
                score: started.elapsed().as_secs_f64(),
                ..Timings::default()
            },
            run_peak_memory_bytes: measured.peak_memory_bytes,
            peak_memory_bytes: measured.peak_memory_bytes,
            score,
        });
    }
    Ok(results)
}

/// Where a result goes: `<results>/<fita version>/<dataset>.json`, or
/// `<dataset>-<tool>.json` for another tool.
pub fn result_path(results: &Path, result: &RunResult) -> PathBuf {
    let name = if result.tool == "fita" {
        format!("{}.json", result.dataset)
    } else {
        format!("{}-{}.json", result.dataset, result.tool)
    };
    results.join(&result.fita.version).join(name)
}

/// Writes `result` under `results` and returns the file.
pub fn write_result(results: &Path, result: &RunResult) -> Result<PathBuf> {
    let path = result_path(results, result);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(result)?;
    text.push('\n');
    std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

/// A short summary of a result, for the terminal.
pub fn summary(result: &RunResult) -> String {
    let pairs = &result.score.unreviewed.pairs;
    let mib = |bytes: Option<u64>| {
        bytes
            .map(|bytes| format!("{:.0} MiB", bytes as f64 / 1_048_576.0))
            .unwrap_or_else(|| "unknown".into())
    };
    let memory = format!(
        "{} (run), {} (all)",
        mib(result.run_peak_memory_bytes),
        mib(result.peak_memory_bytes)
    );
    format!(
        "{tool} on {dataset} (seed {seed}, {records} records): pair precision {p:.4}, recall {r:.4}, F1 {f:.4}\n\
         trap pairs joined: {traps}; records in review: {review:.2} %\n\
         seconds: generate {g:.2}, init {i:.2}, run {run:.2}, export {e:.2}; peak memory {memory}",
        tool = result.tool,
        dataset = result.dataset,
        seed = result.seed,
        records = result.score.records,
        p = pairs.precision,
        r = pairs.recall,
        f = pairs.f1,
        traps = result.score.traps.total_joined,
        review = result.score.review.record_share * 100.0,
        g = result.seconds.generate,
        i = result.seconds.init,
        run = result.seconds.run,
        e = result.seconds.export,
    )
}
