//! Runs a model script in Godot or Blender on this computer, without a window.
use crate::Result;
use crate::setup::Tool;
use std::path::{Path, PathBuf, absolute};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};
use std::{env, fs, io};

/// Run it, and return the file that it wrote.
pub fn run(script: &Path, minutes: u64) -> Result<Vec<u8>> {
    let tool = match script.extension().and_then(|e| e.to_str()) {
        Some("gd") => Tool::Godot,
        Some("py") => Tool::Blender,
        _ => return Err("a script ends in .gd for Godot, or .py for Blender".into()),
    };
    if !script.is_file() {
        return Err(format!("{}: there is no such file", script.display()));
    }
    let program = tool.find().ok_or_else(|| tool.missing())?;
    let script = absolute(script).map_err(|e| format!("{}: {e}", script.display()))?;
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    // It writes to a new folder, so a file from an earlier run is never taken for this one.
    let folder = Folder(env::temp_dir().join(format!("eon-model-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed))));
    fs::create_dir_all(&folder.0).map_err(|e| format!("{}: {e}", folder.0.display()))?;
    let made = folder.0.join("model.glb");
    let mut command = Command::new(&program);
    if tool == Tool::Godot {
        // A script that stops at an error would otherwise wait for ever.
        command.args(["--headless", "--quit-after", "2000", "--script"]).arg(&script).arg("--");
    } else {
        command.args(["--background", "--factory-startup", "--offline-mode", "--python-exit-code", "1", "--python"]).arg(&script).arg("--");
    }
    let process = command.arg(&made).current_dir(&folder.0).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let (said, good) = watch(process, minutes)?;
    let words = said_wrong(tool, &said, &script);
    if !good || !words.is_empty() || !made.is_file() {
        let words = if words.is_empty() { format!("it wrote no file. The script saves to the last argument that it is given\n{}", tail(&said, 8)) } else { words };
        let old = tool.too_old(&program).map(|v| format!("\nThis {} is {v}, which is older than the guide needs. Get another with: eon setup {}", tool.name(), tool.word())).unwrap_or_default();
        return Err(format!("the script failed in {}:\n{}{old}", tool.name(), words.trim_end()));
    }
    // What the script printed is for the one who wrote it.
    for line in said.lines().filter_map(|l| l.strip_prefix("note:")) {
        println!("{}", line.trim());
    }
    fs::read(&made).map_err(|e| format!("{}: {e}", made.display()))
}

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Everything it says, and whether it ended well.
fn watch(mut process: Child, minutes: u64) -> Result<(String, bool)> {
    fn all(mut from: impl io::Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
        spawn(move || { let mut text = vec![]; let _ = from.read_to_end(&mut text); text })
    }
    let (out, err) = (process.stdout.take().map(all), process.stderr.take().map(all));
    let since = Instant::now();
    let status = loop {
        if let Some(status) = process.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if since.elapsed() > Duration::from_secs(minutes * 60) {
            let _ = process.kill();
            let _ = process.wait();
            return Err(format!("the script was still running after {minutes} minutes, so it was stopped. Look for a loop that does not end, or make fewer pieces. --minutes gives it longer"));
        }
        sleep(Duration::from_millis(40));
    };
    let text = [out, err].into_iter().flatten().map(|t| String::from_utf8_lossy(&t.join().unwrap_or_default()).into_owned()).collect::<Vec<_>>().join("\n");
    Ok((text, status.success()))
}

/// The lines that say what is wrong, with the script's own line numbers.
fn said_wrong(tool: Tool, said: &str, script: &Path) -> String {
    let lines: Vec<&str> = said.lines().collect();
    if tool == Tool::Blender {
        let Some(start) = lines.iter().rposition(|l| l.starts_with("Traceback") || l.trim_start().starts_with("File \"") && l.contains(", line ") && !said.contains("Traceback")) else { return String::new() };
        let end = lines[start + 1..].iter().position(|l| l.trim().is_empty() || l.starts_with("Blender quit")).map_or(lines.len(), |n| start + 1 + n);
        return tail(&lines[start..end].join("\n"), 14);
    }
    let name = script.file_name().unwrap_or_default().to_string_lossy();
    let mut told = vec![];
    for (i, line) in lines.iter().enumerate().filter(|(_, l)| l.contains("SCRIPT ERROR:")) {
        told.push(line.trim().to_string());
        // The place follows, as `at: function (res://name.gd:12)`.
        if let Some(place) = lines[i + 1..].iter().take(3).find_map(|l| l.split(&format!("{name}:")).nth(1)) {
            let number: String = place.chars().take_while(char::is_ascii_digit).collect();
            told.push(format!("  line {number} of {name}"));
        }
        if told.len() >= 10 {
            break;
        }
    }
    told.join("\n")
}
fn tail(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}
