//! Runs ffmpeg and ffprobe, which the user installs.
use crate::Result;
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::process::{Command, Stdio};

/// Run a tool and return what it wrote. An error holds the tool's last words.
pub fn run<S: AsRef<OsStr>>(tool: &str, args: impl IntoIterator<Item = S>) -> Result<Vec<u8>> {
    let done = Command::new(tool).args(args).stdin(Stdio::null()).output().map_err(|e| match e.kind() {
        ErrorKind::NotFound => missing(tool),
        _ => format!("{tool}: {e}"),
    })?;
    if done.status.success() {
        return Ok(done.stdout);
    }
    let said = String::from_utf8_lossy(&done.stderr);
    let lines: Vec<_> = said.trim().lines().collect();
    Err(format!("{tool} failed: {}", lines[lines.len().saturating_sub(15)..].join("\n")))
}

/// Check that both tools are there, before starting work that needs them.
pub fn need() -> Result<()> {
    ["ffmpeg", "ffprobe"].iter().try_for_each(|tool| run(tool, ["-version"]).map(|_| ()))
}

fn missing(tool: &str) -> String {
    let how = if cfg!(windows) {
        "winget install Gyan.FFmpeg"
    } else if cfg!(target_os = "macos") {
        "brew install ffmpeg"
    } else {
        "sudo apt install ffmpeg, or your system's own way"
    };
    format!("{tool} is not installed. Install ffmpeg with: {how}")
}
