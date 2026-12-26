//! Character recipes stay editable. A reference sheet is measured on this computer.
mod fit;
use crate::{Result, api::Api, config, job::sha256};
use clap::{Args, Subcommand};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Subcommand)]
pub enum Command {
    /// List the ten built-in characters
    List {
        /// Current project language, defaults to the system language
        #[arg(long)]
        lang: Option<String>,
    },
    /// Build one rigged GLB from a preset
    Make {
        #[arg(long)]
        preset: String,
        #[command(flatten)]
        settings: Settings,
    },
    /// Reuse a saved character, changing only the requested settings
    Refine {
        recipe: PathBuf,
        #[command(flatten)]
        settings: Settings,
    },
}
#[derive(Args)]
pub struct Settings {
    /// A new output folder
    #[arg(long, required_unless_present = "dry_run")]
    out: Option<PathBuf>,
    /// Front-facing character on a plain background. Measured locally
    #[arg(long)]
    sheet: Option<PathBuf>,
    #[arg(long,value_parser=clap::value_parser!(u8).range(6..=90))]
    age: Option<u8>,
    #[arg(long,value_parser=["casual","school","suit"])]
    clothing: Option<String>,
    #[arg(long,value_parser=["mobile","desktop","master"])]
    profile: Option<String>,
    #[arg(long,value_parser=["idle","walking","sitting","talking","all","a_pose"])]
    animation: Option<String>,
    /// Body width adjustment from -1 to 2
    #[arg(long, allow_negative_numbers = true)]
    weight: Option<f32>,
    /// Hair colour in #rrggbb
    #[arg(long)]
    hair_color: Option<String>,
    /// Top colour in #rrggbb
    #[arg(long)]
    shirt_color: Option<String>,
    /// Show just the derived recipe, without contacting the service
    #[arg(long)]
    dry_run: bool,
}
fn base(preset: &str) -> Value {
    json!({"version":1,"preset":preset.to_ascii_lowercase(),"age":25,"clothing":"casual","animation":"all","profile":"desktop","weight":0,"faceWidth":1,"jawWidth":1})
}
fn check(recipe: &Value) -> Result<()> {
    let o = recipe.as_object().ok_or("invalid character recipe")?;
    let base = base("p001");
    if recipe["version"] != 1
        || !(1..=10).any(|i| recipe["preset"] == format!("p{i:03}"))
        || o.keys()
            .any(|k| base.get(k).is_none() && k != "hairColor" && k != "shirtColor")
    {
        return Err("expected a v1 character recipe with p001 to p010".into());
    }
    for (k, lo, hi) in [
        ("age", 6., 90.),
        ("weight", -1., 2.),
        ("faceWidth", 0.85, 1.15),
        ("jawWidth", 0.85, 1.15),
    ] {
        if !recipe[k].as_f64().is_some_and(|v| v >= lo && v <= hi) {
            return Err(format!("{k} must be between {lo} and {hi}"));
        }
    }
    for (k, allowed) in [
        ("clothing", &["casual", "suit", "school"][..]),
        (
            "animation",
            &["idle", "walking", "sitting", "talking", "all", "a_pose"][..],
        ),
        ("profile", &["desktop", "mobile", "master"][..]),
    ] {
        if !allowed.iter().any(|&v| recipe[k] == v) {
            return Err(format!("invalid {k}"));
        }
    }
    for k in ["hairColor", "shirtColor"] {
        if let Some(v) = o.get(k) {
            if !v.as_str().is_some_and(|t| {
                t.len() == 7 && t.starts_with('#') && t[1..].bytes().all(|b| b.is_ascii_hexdigit())
            }) {
                return Err(format!("{k} must be #rrggbb"));
            }
        }
    }
    Ok(())
}
fn save(folder: &Path, name: &str, data: &[u8]) -> Result<()> {
    let p = folder.join(name);
    fs::File::create_new(&p)
        .and_then(|mut f| f.write_all(data))
        .map_err(|e| format!("{}: {e}", p.display()))
}
fn language(locale: &str) -> &'static str {
    let code = locale
        .split('.')
        .next()
        .unwrap_or("")
        .replace('_', "-")
        .to_ascii_lowercase();
    let mut parts = code.split('-');
    match parts.next() {
        Some("zh") if parts.any(|v| matches!(v, "hant" | "tw" | "hk" | "mo")) => "zh-Hant",
        Some("zh") => "zh-Hans",
        Some("es") => "es",
        Some("pt") => "pt-BR",
        Some("hi") => "hi",
        Some("id" | "in") => "id",
        _ => "en",
    }
}
#[test]
fn current_language_only() {
    assert_eq!(language("zh_TW.UTF-8"), "zh-Hant");
    assert_eq!(language("zh-CN"), "zh-Hans");
    assert_eq!(language("pt_BR"), "pt-BR");
    let labels: Value = serde_json::from_str(include_str!("names.json")).unwrap();
    for lang in ["en", "es", "pt-BR", "hi", "id", "zh-Hans", "zh-Hant"] {
        assert_eq!(labels[lang].as_array().unwrap().len(), 10);
    }
}

pub fn run(command: Command) -> Result<()> {
    let (mut recipe, s) = match command {
        Command::List { lang } => {
            let system = lang
                .or_else(|| {
                    ["LC_ALL", "LC_MESSAGES", "LANG"]
                        .iter()
                        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
                })
                .unwrap_or_default();
            let catalog: Value =
                serde_json::from_str(include_str!("names.json")).map_err(|e| e.to_string())?;
            for (i, name) in catalog[language(&system)]
                .as_array()
                .ok_or("missing character labels")?
                .iter()
                .enumerate()
            {
                println!(
                    "p{:03} {}",
                    i + 1,
                    name.as_str().ok_or("invalid character label")?
                );
            }
            return Ok(());
        }
        Command::Make { preset, settings } => (base(&preset), settings),
        Command::Refine { recipe, settings } => {
            let bytes = fs::read(&recipe).map_err(|e| e.to_string())?;
            let v: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            check(&v)?;
            (v, settings)
        }
    };
    check(&recipe)?;
    if let Some(path) = s.sheet {
        fit::apply(&mut recipe, &path)?;
        eprintln!(
            "Approximate silhouette and colour fit. The original sheet stays on this device."
        );
    }
    for (key, val) in [
        ("age", json!(s.age)),
        ("clothing", json!(s.clothing)),
        ("profile", json!(s.profile)),
        ("animation", json!(s.animation)),
        ("weight", json!(s.weight)),
        ("hairColor", json!(s.hair_color)),
        ("shirtColor", json!(s.shirt_color)),
    ] {
        if !val.is_null() {
            recipe[key] = val;
        }
    }
    if s.weight.is_some_and(|w| !w.is_finite()) {
        return Err("invalid weight".into());
    }
    check(&recipe)?;
    if s.dry_run {
        println!("{recipe:#}");
        return Ok(());
    }
    let folder = s.out.as_ref().ok_or("missing output folder")?;
    if folder.exists() {
        return Err("Choose a new output folder to preserve your previous character.".into());
    }
    let model = Api::new(config::service()?).character(&recipe)?;
    let digest = sha256(&model);
    let parent = folder.parent().ok_or("missing output directory")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    fs::create_dir(folder).map_err(|e| e.to_string())?;
    save(folder, "character.glb", &model)?;
    save(folder, "character.json", recipe.to_string().as_bytes())?;
    save(folder, "LICENSE-GNM", include_bytes!("LICENSE-GNM"))?;
    save(
        folder,
        "LICENSE-MAKEHUMAN.md",
        include_bytes!("LICENSE-MAKEHUMAN.md"),
    )?;
    save(
        folder,
        "SHA256SUMS",
        format!("{digest}  character.glb\n").as_bytes(),
    )?;
    println!(
        "{}",
        json!({"model":folder.join("character.glb"),"recipe":folder.join("character.json"),"bytes":model.len(),"sha256":digest})
    );
    Ok(())
}
#[test]
fn recipe_boundary() {
    let mut r = base("P006");
    assert!(check(&r).is_ok());
    r["sheet"] = json!("private.png");
    assert!(check(&r).is_err());
    assert!(check(&base("p011")).is_err());
}
