//! Running the fita binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::{FitaVersion, DOMAIN};

/// The fita binary.
#[derive(Debug, Clone)]
pub struct Fita {
    binary: PathBuf,
}

#[derive(Deserialize)]
struct ReviewList {
    pending: Vec<Pending>,
}

#[derive(Deserialize)]
struct Pending {
    left: String,
    right: String,
}

impl Fita {
    /// The binary at `binary`, or found in `PATH` by that name. A path is
    /// made absolute, as fita runs inside the project folder.
    pub fn new(binary: &Path) -> Self {
        let is_path = binary.components().count() > 1;
        let binary = if is_path {
            std::path::absolute(binary).unwrap_or_else(|_| binary.to_path_buf())
        } else {
            binary.to_path_buf()
        };
        Self { binary }
    }

    fn command(&self, dir: Option<&Path>) -> Command {
        let mut command = Command::new(&self.binary);
        // Messages in English and no colour, whatever the machine says.
        command.env("LANG", "C").env("NO_COLOR", "1");
        if let Some(dir) = dir {
            command.current_dir(dir);
        }
        command
    }

    fn output(&self, what: &str, command: &mut Command) -> Result<Output> {
        let output = command
            .output()
            .with_context(|| format!("running {} for {what}", self.binary.display()))?;
        if !output.status.success() {
            bail!(
                "fita {what} failed ({}):\n{}{}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        Ok(output)
    }

    /// `fita version --output json`.
    pub fn version(&self) -> Result<FitaVersion> {
        let output = self.output(
            "version",
            self.command(None).args(["version", "--output", "json"]),
        )?;
        serde_json::from_slice(&output.stdout).context("reading fita version")
    }

    /// `fita init <project> --pack es --from <file>… --yes --no-copy`: the
    /// suggested mapping, untouched.
    pub fn init(&self, project: &Path, sources: &[PathBuf]) -> Result<()> {
        let mut command = self.command(None);
        command.arg("init").arg(project).args([
            "--pack",
            "es",
            "--domain",
            DOMAIN,
            "--yes",
            "--no-copy",
        ]);
        for source in sources {
            command.arg("--from").arg(source);
        }
        self.output("init", &mut command).map(drop)
    }

    /// `fita run customers`.
    pub fn run(&self, project: &Path) -> Result<()> {
        self.output("run", self.command(Some(project)).args(["run", DOMAIN]))
            .map(drop)
    }

    /// `fita export customers --format dbt --csv --out <folder>`.
    pub fn export(&self, project: &Path, folder: &Path) -> Result<()> {
        self.output(
            "export",
            self.command(Some(project))
                .args(["export", DOMAIN, "--format", "dbt", "--csv", "--out"])
                .arg(folder),
        )
        .map(drop)
    }

    /// `fita review list customers --output json`: the pending pairs, as
    /// record keys.
    pub fn review(&self, project: &Path) -> Result<Vec<(String, String)>> {
        let output = self.output(
            "review list",
            self.command(Some(project))
                .args(["review", "list", DOMAIN, "--output", "json"]),
        )?;
        let list: ReviewList =
            serde_json::from_slice(&output.stdout).context("reading fita review list")?;
        Ok(list
            .pending
            .into_iter()
            .map(|pair| (pair.left, pair.right))
            .collect())
    }
}
