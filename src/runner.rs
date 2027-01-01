//! Runner abstraction — guest control delegation + metrics.

use std::io;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Captured output.
#[derive(Debug, Clone, Default)]
pub struct ProcOutput {
    /// Exit code.
    pub code: i32,
    /// Stdout.
    pub stdout: String,
    /// Stderr.
    pub stderr: String,
}

/// Runner errors.
#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    /// Io failure.
    #[error("io: {0}")]
    Io(#[from] io::Error),
    /// Command failed.
    #[error("command failed: {0}")]
    Failed(String),
}

/// Executes guest-control commands (`qm`, `pct`) and reads metrics.
/// Real implementation shells out; tests use a recording fake.
pub trait Runner {
    /// Run argv, capture output.
    fn exec(&self, argv: &[String]) -> Result<ProcOutput, RunnerError>;
    /// Check whether `binary` exists on PATH.
    fn has_binary(&self, name: &str) -> bool;
    /// Read /proc/stat first line for cpu metrics (None if unavailable).
    fn cpu_sample(&self) -> Option<(u64, u64)>;
    /// Read /proc/meminfo MemTotal/MemAvailable kB.
    fn meminfo(&self) -> Option<(u64, u64)>;
    /// Root filesystem used percentage (0.0–100.0); None if unavailable.
    fn root_fs_used_pct(&self) -> Option<f64>;
}

/// Production runner.
pub struct SysRunner;

impl Runner for SysRunner {
    fn exec(&self, argv: &[String]) -> Result<ProcOutput, RunnerError> {
        if argv.is_empty() {
            return Err(RunnerError::Failed("empty argv".into()));
        }
        let out = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()?;
        Ok(ProcOutput {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    fn has_binary(&self, name: &str) -> bool {
        Command::new("sh")
            .args(["-c", &format!("command -v {name}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn cpu_sample(&self) -> Option<(u64, u64)> {
        let s = std::fs::read_to_string("/proc/stat").ok()?;
        let line = s.lines().next()?;
        let nums: Vec<u64> = line
            .split_whitespace()
            .skip(1)
            .filter_map(|x| x.parse().ok())
            .collect();
        if nums.len() < 4 {
            return None;
        }
        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
        let total: u64 = nums.iter().sum();
        Some((total, idle))
    }

    fn meminfo(&self) -> Option<(u64, u64)> {
        let s = std::fs::read_to_string("/proc/meminfo").ok()?;
        let mut total = None;
        let mut avail = None;
        for l in s.lines() {
            if let Some(rest) = l.strip_prefix("MemTotal:") {
                total = rest
                    .trim()
                    .strip_suffix("kB")
                    .and_then(|v| v.trim().parse().ok());
            }
            if let Some(rest) = l.strip_prefix("MemAvailable:") {
                avail = rest
                    .trim()
                    .strip_suffix("kB")
                    .and_then(|v| v.trim().parse().ok());
            }
        }
        Some((total?, avail?))
    }

    fn root_fs_used_pct(&self) -> Option<f64> {
        // Use `df -k /` to get root fs usage — portable across Linux kernels.
        let out = Command::new("df")
            .args(["-k", "/"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        // df output: header + one data line: Filesystem 1K-blocks Used Available Use% Mountpoint
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text.lines().nth(1)?;
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            return None;
        }
        // cols[3] = Available, cols[2] = Used
        let used: u64 = cols[2].parse().ok()?;
        let avail: u64 = cols[3].parse().ok()?;
        let total = used + avail;
        if total == 0 {
            return Some(0.0);
        }
        Some((used as f64 / total as f64 * 1000.0).round() / 10.0)
    }
}

/// Recording fake for tests: scripted exec outputs + synthetic metrics.
#[derive(Debug, Default)]
pub struct RecordingRunner {
    /// Recorded exec calls.
    pub calls: Mutex<Vec<Vec<String>>>,
    /// Scripted outputs keyed by binary name; default success.
    pub outputs: Mutex<std::collections::BTreeMap<String, ProcOutput>>,
    /// Binaries the fake claims to have.
    pub binaries: Mutex<std::collections::BTreeSet<String>>,
    /// cpu samples queue (total,idle).
    pub cpu: Mutex<std::collections::VecDeque<(u64, u64)>>,
    /// meminfo (total_kb, avail_kb).
    pub mem: Mutex<Option<(u64, u64)>>,
    /// Root fs used percent.
    pub root_pct: Mutex<Option<f64>>,
    /// Fail all execs when true.
    pub fail_exec: Mutex<bool>,
}

impl RecordingRunner {
    /// New runner claiming qm+pct exist.
    pub fn with_qm_pct() -> Self {
        let r = Self::default();
        r.binaries
            .lock()
            .unwrap()
            .extend(["qm".into(), "pct".into(), "vzdump".into()]);
        r
    }
}

impl Runner for RecordingRunner {
    fn exec(&self, argv: &[String]) -> Result<ProcOutput, RunnerError> {
        self.calls.lock().unwrap().push(argv.to_vec());
        if *self.fail_exec.lock().unwrap() {
            return Err(RunnerError::Failed("exec denied".into()));
        }
        let bin = argv.first().map(|s| s.as_str()).unwrap_or("");
        Ok(self
            .outputs
            .lock()
            .unwrap()
            .get(bin)
            .cloned()
            .unwrap_or_default())
    }

    fn has_binary(&self, name: &str) -> bool {
        self.binaries.lock().unwrap().contains(name)
    }

    fn cpu_sample(&self) -> Option<(u64, u64)> {
        self.cpu.lock().unwrap().pop_front()
    }

    fn meminfo(&self) -> Option<(u64, u64)> {
        *self.mem.lock().unwrap()
    }

    fn root_fs_used_pct(&self) -> Option<f64> {
        *self.root_pct.lock().unwrap()
    }
}

/// Unix now.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
