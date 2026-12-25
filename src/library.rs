//! The shared library: finished models, textures, sounds and code that anyone can use again.
use crate::api::{Api, text};
use crate::{Result, config};
use clap::Subcommand;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum Command {
    /// Look for things to use again. Give one short phrase for each thing you need, in any language. Other words for the same thing go after a bar: "划艇 | rowing boat | dinghy"
    Find {
        #[arg(required = true, num_args = 1..=20)]
        needs: Vec<String>,
        #[command(flatten)]
        filters: Filters,
    },
    /// Show what one asset is, its size and how accurate it is
    Show { id: String },
    /// Save one asset's files
    Get {
        id: String,
        /// The folder to save in
        #[arg(long, default_value = "from-library")]
        out: PathBuf,
    },
}

/// What everything found must meet.
#[derive(clap::Args)]
pub struct Filters {
    /// Only this kind. A texture is a picture
    #[arg(long, value_parser = ["model", "picture", "sound", "music", "voice", "video", "code"])]
    kind: Option<String>,
    #[arg(long, value_parser = ["realistic", "stylised", "cartoon", "pixel", "diagram"])]
    style: Option<String>,
    /// Fits this year. A year BC is negative
    #[arg(long, allow_negative_numbers = true)]
    year: Option<i64>,
    /// Only models that move
    #[arg(long)]
    animated: bool,
    /// Only sounds, music and films that repeat without a seam
    #[arg(long)]
    loops: bool,
    #[arg(long)]
    max_triangles: Option<u64>,
    /// The largest file to load
    #[arg(long)]
    max_mb: Option<f64>,
    #[arg(long)]
    min_metres: Option<f64>,
    #[arg(long)]
    max_metres: Option<f64>,
    #[arg(long)]
    min_seconds: Option<f64>,
    #[arg(long)]
    max_seconds: Option<f64>,
}
impl Filters {
    fn json(&self) -> Value {
        let all = json!({ "kind": self.kind, "style": self.style, "year": self.year, "animated": self.animated.then_some(true), "loops": self.loops.then_some(true),
            "maxTriangles": self.max_triangles, "maxBytes": self.max_mb.map(|mb| mb * 1_048_576.0), "minMetres": self.min_metres, "maxMetres": self.max_metres,
            "minSeconds": self.min_seconds, "maxSeconds": self.max_seconds });
        all.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into()
    }
}

pub fn run(command: Command) -> Result<()> {
    let api = Api::new(config::service()?);
    match command {
        Command::Find { needs, filters } => {
            for result in search(&api, "assets", &needs, filters.json())? {
                println!("{}:", field(&result, "need"));
                let found = result["matches"].as_array().cloned().unwrap_or_default();
                if let (true, Some(misses)) = (found.is_empty(), result["nearly"]["misses"].as_array()) {
                    let misses: Vec<_> = misses.iter().filter_map(Value::as_str).collect();
                    println!("  nothing that meets every filter. Nearest: {} ({}), which does not meet: {}", field(&result["nearly"], "id"), field(&result["nearly"], "kind"), misses.join(", "));
                } else if found.is_empty() {
                    println!("  nothing. Make it yourself");
                }
                for a in found {
                    println!("  {} ({}, {}): {}", field(&a, "id"), field(&a, "kind"), megabytes(a["bytes"].as_u64()), field(&a, "summary"));
                }
            }
            Ok(())
        }
        Command::Show { id } => {
            let mut asset = api.get(&format!("assets/{}", name(&id)?))?;
            if let Some(files) = asset["files"].as_array_mut() {
                files.iter_mut().filter_map(Value::as_object_mut).for_each(|f| { f.remove("url"); f.remove("sha256"); });
            }
            println!("{asset:#}");
            Ok(())
        }
        Command::Get { id, out } => {
            let asset = api.get(&format!("assets/{}", name(&id)?))?;
            let folder = out.join(&id);
            for file in asset["files"].as_array().into_iter().flatten() {
                let to = inside(&folder, &text(file, "name")?)?;
                api.download(&text(file, "url")?, file["bytes"].as_u64().unwrap_or(0), &to)?;
                println!("{}", to.display());
            }
            let row = json!({ "source": "library", "library": format!("{id}@{}", asset["version"]) });
            println!("In rights.json, for these files: {row}");
            Ok(())
        }
    }
}

/// One result for each need: what was asked, and what was found for it.
pub fn search(api: &Api, place: &str, needs: &[String], mut body: Value) -> Result<Vec<Value>> {
    body["needs"] = json!(needs);
    Ok(api.post(&format!("{place}/search"), &body)?["results"].as_array().cloned().unwrap_or_default())
}

pub fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or("")
}
pub fn megabytes(bytes: Option<u64>) -> String {
    format!("{:.1} MB", bytes.unwrap_or(0) as f64 / 1_048_576.0)
}
/// Small letters, digits and single hyphens.
pub fn is_name(text: &str) -> bool {
    text.len() <= 120 && text.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}
fn name(id: &str) -> Result<&str> {
    if is_name(id) { Ok(id) } else { Err(format!("{id} is not an asset's id. Find one with: eon library find")) }
}
/// Where a file from the service goes. Its name must stay in the folder.
pub fn inside(folder: &Path, name: &str) -> Result<PathBuf> {
    let good = !name.is_empty() && name.split('/').all(|p| p.starts_with(|c: char| c.is_ascii_alphanumeric()) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)));
    if !good {
        return Err(format!("the service sent a file name that is not safe: {name}"));
    }
    let to = name.split('/').fold(folder.to_path_buf(), |p, part| p.join(part));
    let parent = to.parent().unwrap_or(folder);
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    Ok(to)
}
