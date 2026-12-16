//! The machine a run is on, and the memory of the processes it started.

use std::process::Command;

use serde::{Deserialize, Serialize};

/// The machine.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    /// CPU model, if the system says.
    pub cpu: Option<String>,
    /// Logical cores.
    pub cores: usize,
    /// Memory in bytes, if the system says.
    pub memory_bytes: Option<u64>,
    /// Operating system and architecture, such as `linux x86_64`.
    pub os: String,
}

fn sysctl(name: &str) -> Option<String> {
    let output = Command::new("sysctl").args(["-n", name]).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|text| !text.is_empty())
}

fn proc_field(file: &str, field: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    text.lines()
        .find(|line| line.starts_with(field))
        .and_then(|line| line.split_once(':'))
        .map(|(_, value)| value.trim().to_string())
}

impl Machine {
    /// The machine this runs on.
    pub fn detect() -> Self {
        let cpu = proc_field("/proc/cpuinfo", "model name")
            .or_else(|| sysctl("machdep.cpu.brand_string"));
        let memory_bytes = proc_field("/proc/meminfo", "MemTotal")
            .and_then(|value| value.trim_end_matches(" kB").trim().parse::<u64>().ok())
            .map(|kib| kib * 1024)
            .or_else(|| sysctl("hw.memsize").and_then(|value| value.parse().ok()));
        Self {
            cpu,
            cores: std::thread::available_parallelism().map_or(1, |cores| cores.get()),
            memory_bytes,
            os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        }
    }
}

/// The largest resident memory of the child processes waited for so far,
/// in bytes.
#[cfg(unix)]
pub fn children_peak_memory() -> Option<u64> {
    use nix::sys::resource::{getrusage, UsageWho};
    let usage = getrusage(UsageWho::RUSAGE_CHILDREN).ok()?;
    let max = u64::try_from(usage.max_rss()).ok()?;
    // macOS gives bytes; Linux and the BSDs give KiB.
    if cfg!(target_os = "macos") {
        Some(max)
    } else {
        Some(max * 1024)
    }
}

/// The largest resident memory of the child processes: unknown here.
#[cfg(not(unix))]
pub fn children_peak_memory() -> Option<u64> {
    None
}
