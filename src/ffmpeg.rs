//! Runs ffmpeg and ffprobe.
use crate::Result;
use crate::setup::{self, Tool};
use serde_json::Value;
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Run a tool and return what it wrote. An error holds the tool's last words.
pub fn run<S: AsRef<OsStr>>(tool: &str, args: impl IntoIterator<Item = S>) -> Result<Vec<u8>> {
    Ok(finish(tool, args)?.stdout)
}

/// Run a tool and return what it said beside its result, such as measurements.
pub fn said<S: AsRef<OsStr>>(tool: &str, args: impl IntoIterator<Item = S>) -> Result<String> {
    Ok(String::from_utf8_lossy(&finish(tool, args)?.stderr).into_owned())
}

fn finish<S: AsRef<OsStr>>(tool: &str, args: impl IntoIterator<Item = S>) -> Result<Output> {
    let done = Command::new(setup::ffmpeg(tool)).args(args).stdin(Stdio::null()).output().map_err(|e| match e.kind() {
        ErrorKind::NotFound => Tool::Ffmpeg.missing(),
        _ => format!("{tool}: {e}"),
    })?;
    if done.status.success() {
        return Ok(done);
    }
    let said = String::from_utf8_lossy(&done.stderr);
    let lines: Vec<_> = said.trim().lines().collect();
    Err(format!("{tool} failed: {}", lines[lines.len().saturating_sub(15)..].join("\n")))
}

/// Run ffmpeg on bytes, and return what it wrote.
pub fn through<const N: usize>(args: [&str; N], input: &[u8]) -> Result<Vec<u8>> {
    let mut process = Command::new(setup::ffmpeg("ffmpeg")).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| if e.kind() == ErrorKind::NotFound { Tool::Ffmpeg.missing() } else { format!("ffmpeg: {e}") })?;
    let mut to = process.stdin.take().ok_or("ffmpeg takes no input")?;
    let done = std::thread::scope(|s| {
        // Write beside reading, or both would wait for each other.
        s.spawn(move || std::io::Write::write_all(&mut to, input));
        process.wait_with_output()
    }).map_err(|e| format!("ffmpeg: {e}"))?;
    if done.status.success() { Ok(done.stdout) } else { Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&done.stderr).trim())) }
}

/// What a video file holds.
pub struct Video {
    pub width: u32,
    pub height: u32,
    pub frames: i64,
    pub rate: String,
    /// Codec and pixel format. Files that agree here, and in size and rate, can be joined as they are.
    pub format: String,
    pub sound: bool,
}

pub fn video(path: &Path) -> Result<Video> {
    let args = ["-v", "error", "-count_packets", "-show_entries", "stream=codec_type,codec_name,profile,pix_fmt,width,height,r_frame_rate,nb_read_packets", "-of", "json"];
    let raw = run("ffprobe", args.iter().map(OsStr::new).chain([path.as_os_str()]))?;
    let data: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let streams = data["streams"].as_array().map(Vec::as_slice).unwrap_or_default();
    let v = streams.iter().find(|s| s["codec_type"] == "video").ok_or_else(|| format!("{} has no picture in it", path.display()))?;
    let text = |name: &str| v[name].as_str().unwrap_or("").to_string();
    Ok(Video {
        width: v["width"].as_u64().unwrap_or(0) as u32,
        height: v["height"].as_u64().unwrap_or(0) as u32,
        frames: text("nb_read_packets").parse().unwrap_or(0),
        rate: text("r_frame_rate"),
        format: [text("codec_name"), text("profile"), text("pix_fmt")].join(" "),
        sound: streams.iter().any(|s| s["codec_type"] == "audio"),
    })
}

/// A rate such as 30000/1001 as a number.
pub fn per_second(rate: &str) -> f64 {
    rate.split_once('/').and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?)).filter(|r| r.is_finite() && *r > 0.0).unwrap_or(24.0)
}

/// Check that both tools are there, before starting work that needs them.
pub fn need() -> Result<()> {
    ["ffmpeg", "ffprobe"].iter().try_for_each(|tool| run(tool, ["-version"]).map(|_| ()))
}
