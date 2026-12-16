//! Other tools on the same dataset, scored by the same code: Splink.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// Time and memory of one command, as `fita-bench measure` writes them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    /// Wall clock seconds.
    pub seconds: f64,
    /// Largest resident memory of the command and its children, in bytes.
    pub peak_memory_bytes: Option<u64>,
    /// Whether it ended well.
    pub success: bool,
}

/// Runs `command` and measures it. Meant for a process of its own (the
/// hidden `fita-bench measure`), as the memory is that of every child this
/// process has waited for.
pub fn measure(command: &[OsString]) -> Result<Measured> {
    let Some((program, args)) = command.split_first() else {
        bail!("nothing to measure");
    };
    let started = Instant::now();
    let status = Command::new(program)
        .args(args)
        .status()
        .with_context(|| format!("running {}", program.to_string_lossy()))?;
    Ok(Measured {
        seconds: started.elapsed().as_secs_f64(),
        peak_memory_bytes: crate::machine::children_peak_memory(),
        success: status.success(),
    })
}

/// What the Splink script writes next to its groups.
#[derive(Debug, Clone, Deserialize)]
pub struct SplinkMeta {
    /// Splink version.
    pub version: String,
}

/// How to run Splink.
#[derive(Debug, Clone)]
pub struct Splink {
    /// The Python with the packages of `comparisons/splink/requirements.txt`.
    pub python: PathBuf,
    /// The `fita-bench` binary, to measure Python in a process of its own.
    pub runner: PathBuf,
}

impl Splink {
    /// Runs `comparisons/splink/run.py` on the dataset in `data`, writing
    /// into `work`. Returns the groups file, the Splink version and the
    /// measure.
    pub fn run(
        &self,
        root: &Path,
        data: &Path,
        work: &Path,
    ) -> Result<(PathBuf, String, Measured)> {
        let script = root.join("comparisons/splink/run.py");
        if !script.is_file() {
            bail!("{} is missing", script.display());
        }
        let groups = work.join("splink.csv");
        let meta = work.join("splink-meta.json");
        let measured_file = work.join("splink-measure.json");
        let status = Command::new(&self.runner)
            .arg("measure")
            .arg("--out")
            .arg(&measured_file)
            .arg("--")
            .arg(&self.python)
            .arg("-I")
            .arg(&script)
            .arg("--data")
            .arg(data)
            .arg("--out")
            .arg(&groups)
            .arg("--meta")
            .arg(&meta)
            .status()
            .context("running the Splink comparison")?;
        let measured: Measured = serde_json::from_str(
            &std::fs::read_to_string(&measured_file).context("reading the Splink measure")?,
        )?;
        if !status.success() || !measured.success {
            bail!(
                "Splink failed; install comparisons/splink/requirements.txt in {}",
                self.python.display()
            );
        }
        let meta: SplinkMeta = serde_json::from_str(
            &std::fs::read_to_string(&meta).context("reading splink-meta.json")?,
        )?;
        Ok((groups, meta.version, measured))
    }
}
