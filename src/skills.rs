//! Adds the EonMakers skill to AI agents. A manifest beside it lists the files written and their
//! contents, so that nothing else is ever changed or removed.
use crate::Result;
use crate::job::sha256;
use clap::{Args, Subcommand, ValueEnum};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

const NAME: &str = "eonmakers";
const MANIFEST: &str = ".eon.json";
pub const FILES: &[(&str, &str)] = &[("SKILL.md", include_str!("../skills/eonmakers/SKILL.md"))];

#[derive(Subcommand)]
pub enum Command {
    /// Add the skill, or bring it up to date
    Install(Where),
    /// Bring every installed copy up to date
    Update(Where),
    /// Show where the skill is installed
    Status(Where),
    /// Remove the skill
    Uninstall(Where),
}

#[derive(Args)]
pub struct Where {
    /// Which agent
    #[arg(long, value_enum, default_value = "all")]
    agent: Agent,
    /// Use this project's folder instead of your account's
    #[arg(long, value_name = "FOLDER", num_args = 0..=1, default_missing_value = ".")]
    project: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Agent {
    Codex,
    Claude,
    Agy,
    All,
}

impl Agent {
    fn name(self) -> &'static str {
        match self {
            Agent::Codex => "Codex",
            Agent::Claude => "Claude Code",
            Agent::Agy => "agy",
            Agent::All => "all",
        }
    }
    /// Where this agent looks for skills.
    fn folder(self, project: Option<&Path>) -> Result<PathBuf> {
        if let Some(project) = project {
            return Ok(project.join(if self == Agent::Claude { ".claude" } else { ".agents" }).join("skills"));
        }
        let home = env::home_dir().filter(|h| h.is_absolute()).ok_or("your home folder could not be found")?;
        Ok(match self {
            Agent::Claude => env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()).map_or(home.join(".claude"), PathBuf::from).join("skills"),
            Agent::Agy => home.join(".gemini").join("config").join("skills"),
            _ => home.join(".agents").join("skills"),
        })
    }
}

#[derive(PartialEq)]
enum State {
    Absent,
    /// A folder with this name that `eon` did not make.
    Foreign,
    Current,
    Old,
    /// Files someone changed after installation.
    Changed(Vec<String>),
}

pub fn run(command: Command) -> Result<()> {
    let (place, act): (Where, fn(&Path) -> Result<String>) = match command {
        Command::Install(place) => (place, install),
        Command::Update(place) => (place, |folder| if state(folder)? == State::Absent { Ok("not installed".into()) } else { install(folder) }),
        Command::Status(place) => (place, |folder| {
            Ok(match state(folder)? {
                State::Absent => "not installed".into(),
                State::Foreign => "a different skill has this name".into(),
                State::Current => "installed".into(),
                State::Old => "installed, older version. Run eon skills update".into(),
                State::Changed(files) => format!("installed, changed by hand: {}", files.join(", ")),
            })
        }),
        Command::Uninstall(place) => (place, uninstall),
    };
    if let Some(project) = &place.project && !project.is_dir() {
        return Err(format!("{} is not a folder", project.display()));
    }
    let agents = if place.agent == Agent::All { vec![Agent::Codex, Agent::Claude, Agent::Agy] } else { vec![place.agent] };
    // In a project, Codex and agy share one folder.
    let mut places: Vec<(PathBuf, Vec<&str>)> = vec![];
    for agent in agents {
        let folder = agent.folder(place.project.as_deref())?.join(NAME);
        match places.iter_mut().find(|(f, _)| *f == folder) {
            Some((_, names)) => names.push(agent.name()),
            None => places.push((folder, vec![agent.name()])),
        }
    }
    let mut failed = false;
    for (folder, names) in places {
        let names = names.join(" and ");
        match act(&folder) {
            Ok(line) => println!("{names}: {line} ({})", folder.display()),
            Err(error) => {
                eprintln!("eon: {names}: {error} ({})", folder.display());
                failed = true;
            }
        }
    }
    if failed { Err("not every agent was changed".into()) } else { Ok(()) }
}

fn explain(path: &Path) -> impl Fn(io::Error) -> String {
    move |e| format!("{}: {e}", path.display())
}

fn manifest(folder: &Path) -> Result<Option<Map<String, Value>>> {
    let path = folder.join(MANIFEST);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(explain(&path)(e)),
    };
    let files = serde_json::from_str::<Value>(&raw).ok().and_then(|v| v["files"].as_object().cloned());
    // Only plain names: a changed manifest must not reach files outside this folder.
    match files {
        Some(files) if files.keys().all(|n| Path::new(n).components().count() == 1 && !n.contains(['/', '\\', ':']) && n != "." && n != "..") => Ok(Some(files)),
        _ => Err(format!("{} is damaged", path.display())),
    }
}

fn state(folder: &Path) -> Result<State> {
    match fs::symlink_metadata(folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(State::Absent),
        Err(e) => return Err(explain(folder)(e)),
        Ok(found) if !found.is_dir() => return Ok(State::Foreign),
        Ok(_) => {}
    }
    let Some(files) = manifest(folder)? else { return Ok(State::Foreign) };
    let changed: Vec<String> = files.iter()
        .filter(|(name, hash)| fs::read(folder.join(name)).is_ok_and(|bytes| **hash != sha256(&bytes).as_str() && !ours(name, &bytes)))
        .map(|(name, _)| name.clone()).collect();
    if !changed.is_empty() {
        return Ok(State::Changed(changed));
    }
    let current = files.len() == FILES.len() && FILES.iter().all(|(name, _)| fs::read(folder.join(name)).is_ok_and(|bytes| ours(name, &bytes)));
    Ok(if current { State::Current } else { State::Old })
}

/// Whether this is the text this version installs, as after an interrupted update.
fn ours(name: &str, bytes: &[u8]) -> bool {
    FILES.iter().any(|(n, text)| *n == name && text.as_bytes() == bytes)
}

fn install(folder: &Path) -> Result<String> {
    let before = state(folder)?;
    match &before {
        State::Foreign => return Err("a different skill has this name. Nothing was changed".into()),
        State::Changed(files) => return Err(format!("{} was changed by hand. Move your copy elsewhere, then run this again", files.join(", "))),
        State::Current => return Ok("up to date".into()),
        State::Absent | State::Old => {}
    }
    let old = if before == State::Old { manifest(folder)?.unwrap_or_default() } else { Map::new() };
    for (name, _) in FILES {
        if !old.contains_key(*name) && folder.join(name).exists() {
            return Err(format!("{name} is not from eon. Nothing was changed"));
        }
    }
    fs::create_dir_all(folder).map_err(explain(folder))?;
    // A new folder gets its manifest first, so that an interrupted run can be repeated.
    let files: Map<String, Value> = FILES.iter().map(|(name, text)| (name.to_string(), sha256(text.as_bytes()).into())).collect();
    let write = |name: &str, text: &str| {
        let (path, part) = (folder.join(name), folder.join(format!("{name}.part")));
        fs::write(&part, text).and_then(|()| fs::rename(&part, &path)).map_err(explain(&path))
    };
    let listed = serde_json::to_string_pretty(&json!({ "made_by": "eon", "version": env!("CARGO_PKG_VERSION"), "files": files })).map_err(|e| e.to_string())?;
    if before == State::Absent {
        write(MANIFEST, &listed)?;
    }
    for (name, text) in FILES {
        write(name, text)?;
    }
    for name in old.keys().filter(|n| !files.contains_key(*n)) {
        remove(&folder.join(name))?;
    }
    write(MANIFEST, &listed)?;
    Ok(if before == State::Absent { "installed" } else { "updated" }.into())
}

fn uninstall(folder: &Path) -> Result<String> {
    let mut kept = vec![];
    match state(folder)? {
        State::Absent => return Ok("not installed".into()),
        State::Foreign => return Err("a different skill has this name. Nothing was removed".into()),
        State::Changed(files) => kept = files,
        State::Current | State::Old => {}
    }
    for name in manifest(folder)?.unwrap_or_default().keys().filter(|n| !kept.contains(n)) {
        remove(&folder.join(name))?;
    }
    remove(&folder.join(MANIFEST))?;
    // Only an empty folder goes. Anything else in it belongs to someone else.
    let gone = fs::remove_dir(folder).is_ok();
    Ok(if gone { "removed".into() } else { "removed. Files that are not from eon, or were changed by hand, were kept".to_string() })
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(explain(path)(e)),
        _ => Ok(()),
    }
}
