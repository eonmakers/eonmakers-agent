//! `eon lab`: small worlds that a visitor plays with in a browser. A starter, a page to try it on, and a check
//! that opens it as a laptop and a phone do.
use crate::browser::{Page, View};
use crate::film::takes::save;
use crate::picture::{self, Cell, Picture};
use crate::web::{self, Reply, Request, Tool, real, text};
use crate::{Result, ffmpeg};
use clap::{Args, Subcommand};
use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::thread;

#[derive(Subcommand)]
pub enum Command {
    /// Start a folder with a complete small lab, to play and to learn from
    New { folder: PathBuf },
    /// Show a lab, or any folder with an index.html, in the browser
    Open {
        folder: PathBuf,
        #[command(flatten)]
        web: web::Options,
    },
    /// Open a lab as a laptop and a phone do, and report what would lose a visitor
    Check(Check),
}
#[derive(Args)]
#[group(id = "lab_check")]
pub struct Check {
    /// A folder with an index.html, or an address
    lab: String,
    /// A folder for the pictures
    #[arg(long)]
    out: PathBuf,
    /// Languages to try, opened with ?lang=, such as en,zh-Hans
    #[arg(long, value_delimiter = ',')]
    lang: Vec<String>,
    /// Seconds that the page needs before it is ready
    #[arg(long, default_value_t = 2.0)]
    wait: f64,
}

const STARTER: &[(&str, &[u8])] = &[
    ("index.html", include_bytes!("starter/index.html")),
    ("kit.js", include_bytes!("starter/kit.js")),
    ("kit.css", include_bytes!("starter/kit.css")),
    ("model.js", include_bytes!("starter/model.js")),
    ("model.test.mjs", include_bytes!("starter/model.test.mjs")),
    ("lab.js", include_bytes!("starter/lab.js")),
    ("sprites.png", include_bytes!("starter/sprites.png")),
    ("stage3d.js", include_bytes!("starter/stage3d.js")),
];

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::New { folder } => {
            if folder.join("index.html").exists() {
                return Err(format!("{} already has an index.html", folder.display()));
            }
            STARTER.iter().try_for_each(|(name, bytes)| save(&folder.join(name), bytes))?;
            println!("{}: One spark, a complete lab. Play it with: eon lab open {}", folder.display(), folder.display());
            Ok(())
        }
        Command::Open { folder, web } => {
            let folder = home(&folder)?;
            if web.serving() {
                return web.serve(Folder(Mutex::new(folder)));
            }
            let name = text(&folder)?;
            web::show("lab", &web, &["lab".into(), "open".into(), name.into()], Some(&json!({ "folder": name })))
        }
        Command::Check(o) => check(&o),
    }
}

fn home(folder: &Path) -> Result<PathBuf> {
    let folder = real(folder)?;
    if folder.join("index.html").is_file() { Ok(folder) } else { Err(format!("{} has no index.html", folder.display())) }
}

/// The files of one folder.
struct Folder(Mutex<PathBuf>);
impl Tool for Folder {
    fn reply(&self, request: &Request) -> Result<Reply> {
        let mut folder = self.0.lock().map_err(|e| e.to_string())?;
        if request.method != "GET" {
            if request.path != "/api/open" {
                return Ok(Reply::Missing);
            }
            *folder = home(Path::new(request.body["folder"].as_str().ok_or("name a folder")?))?;
            return Ok(Reply::Json(200, json!({ "ok": true })));
        }
        let path = percent_encoding::percent_decode_str(request.path.trim_start_matches('/')).decode_utf8_lossy().into_owned();
        // Only what is inside the folder.
        if !Path::new(&path).components().all(|c| matches!(c, Component::Normal(_))) {
            return Ok(Reply::Missing);
        }
        let mut file = folder.join(path);
        if file.is_dir() {
            file = file.join("index.html");
        }
        Ok(if file.is_file() { Reply::File(kind(&file), file) } else { Reply::Missing })
    }
    fn state(&self) -> (String, bool) {
        (self.0.lock().map(|f| f.display().to_string()).unwrap_or_default(), false)
    }
}
/// Serve a folder for as long as this process runs, for its own browser. Returns its address.
pub fn serve(folder: &Path) -> Result<String> {
    web::quietly(Folder(Mutex::new(folder.into())))
}
pub(crate) fn kind(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "txt" | "md" => "text/plain; charset=utf-8",
        "vtt" => "text/vtt; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "wasm" => "application/wasm",
        "woff2" => "font/woff2",
        "glb" => "model/gltf-binary",
        _ => "application/octet-stream",
    }
}

// ---------------------------------------------------------------- the check

const SCREENS: [(&str, u32, u32, bool); 3] = [("laptop", 1280, 760, false), ("phone", 360, 660, true), ("phone-side", 740, 360, true)];
/// More words than this before the first touch is a page to read, not a lab.
const START_WORDS: u64 = 40;
const FRAMES: &str = "new Promise(done => { let n = 0; const t = performance.now(); (function f() { n++; const d = performance.now() - t; d > 1500 ? done(Math.round(n / d * 1000)) : requestAnimationFrame(f); })(); })";

struct Visit {
    failed: Vec<String>,
    unsure: Vec<String>,
    pictures: Vec<(String, Picture)>,
}

/// The part of the points that changed, and how much the picture varies.
fn differ(a: &Picture, b: &Picture) -> f64 {
    let grey = |p: &[u8; 4]| (p[0] as i32 * 299 + p[1] as i32 * 587 + p[2] as i32 * 114) / 1000;
    a.points.iter().zip(&b.points).filter(|(a, b)| (grey(a) - grey(b)).abs() > 12).count() as f64 / a.points.len().max(1) as f64
}
fn varies(p: &Picture) -> f64 {
    let grey: Vec<f64> = p.points.iter().step_by(7).map(|p| p[0] as f64 * 0.299 + p[1] as f64 * 0.587 + p[2] as f64 * 0.114).collect();
    let mean = grey.iter().sum::<f64>() / grey.len() as f64;
    (grey.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / grey.len() as f64).sqrt()
}

fn visit(o: &Check, address: &str, name: &str, (width, height, touch): (u32, u32, bool)) -> Result<Visit> {
    let mut v = Visit { failed: vec![], unsure: vec![], pictures: vec![] };
    let mut page = Page::start(View { width, height, scale: if touch { 3 } else { 1 }, touch }, &[])?;
    let shot = |page: &mut Page, v: &mut Visit, what: &str| -> Result<Picture> {
        let png = page.picture()?;
        save(&o.out.join(format!("{}-{what}.png", name.replace(' ', "-"))), &png)?;
        let picture = Picture::decode(&png)?;
        v.pictures.push((format!("{name} {what}"), picture.clone()));
        Ok(picture)
    };
    let look = format!("({})({touch})", include_str!("look.js").split_once('\n').map_or("", |s| s.1).trim());
    let wait = (o.wait * 1000.0) as u32;
    page.go(address)?;
    page.pause(wait)?;
    let first = page.run(&look)?;
    let before = shot(&mut page, &mut v, "1-start")?;
    let rate = page.run(FRAMES)?.as_f64().unwrap_or(0.0);
    // One touch in the middle must change something at once.
    let calm = Picture::decode(&page.picture()?)?;
    page.touch(width as f64 / 2.0, height as f64 / 2.0, touch)?;
    page.pause(500)?;
    let after = shot(&mut page, &mut v, "2-touched")?;
    let (idle, moved) = (differ(&before, &calm), differ(&calm, &after));
    let second = page.run(&look)?;
    let mut last = second.clone();
    if page.run("!!window.__lab")? == true {
        page.go(address)?;
        page.pause(wait)?;
        match page.run("(async () => { await window.__lab.solve(); return !!window.__lab.state().done; })()") {
            Ok(done) if done == true => {}
            Ok(_) => v.failed.push("the lab could not be finished".into()),
            Err(e) => v.failed.push(format!("the lab could not be finished: {e}")),
        }
        page.pause(600)?;
        shot(&mut page, &mut v, "3-solved")?;
        last = page.run(&look)?;
    } else {
        v.unsure.push("there is no window.__lab, so finishing the lab was not tried".into());
    }

    let mut bad = |test: bool, text: String| if test { v.failed.push(text) };
    let mut errors: Vec<_> = page.problems.iter().chain(&page.complaints).cloned().collect();
    errors.dedup();
    bad(!errors.is_empty(), format!("errors on the page: {}", errors.iter().take(3).cloned().collect::<Vec<_>>().join("; ")));
    let site = |url: &str| url.split_once("://").filter(|(s, _)| s.starts_with("http") || s.starts_with("ws")).map(|(_, rest)| rest.split(['/', '?']).next().unwrap_or_default().to_string());
    let mut others: Vec<_> = page.asked.values().filter_map(|u| site(u)).filter(|s| Some(s) != site(address).as_ref()).collect();
    others.sort();
    others.dedup();
    bad(!others.is_empty(), format!("it loads from other sites: {}", others.join(", ")));
    let words = first["words"].as_u64().unwrap_or(0);
    bad(words > START_WORDS, format!("{words} words before the first touch. Use {START_WORDS} or fewer"));
    bad(varies(&before).max(varies(&after)) < 6.0, "the screen looks empty".into());
    bad(moved < (idle * 1.5).max(0.004), "a touch in the middle changes almost nothing".into());
    for (when, seen) in [("at the start", &first), ("after a touch", &second), ("at the end", &last)] {
        bad(seen["wide"] == true, format!("wider than the screen {when}"));
        for (key, what) in [("outside", "off the screen"), ("cut", "text cut off"), ("small", "text under 12 px"), ("tiny", "smaller than a finger (40 px)"), ("unnamed", "a control without a name")] {
            let some: Vec<_> = seen[key].as_array().into_iter().flatten().filter_map(Value::as_str).take(4).collect();
            bad(!some.is_empty(), format!("{what} {when}: {}", some.join("; ")));
        }
    }
    if rate < 30.0 {
        v.unsure.push(format!("only {rate:.0} frames a second on this computer. Try it on a real phone"));
    }
    Ok(v)
}

fn check(o: &Check) -> Result<()> {
    ffmpeg::need()?;
    let address = if o.lab.starts_with("http") { o.lab.clone() } else { serve(&home(Path::new(&o.lab))?)? };
    let langs: Vec<Option<&String>> = if o.lang.is_empty() { vec![None] } else { o.lang.iter().map(Some).collect() };
    let mut visits = vec![];
    for lang in langs {
        let address = lang.map_or(address.clone(), |l| format!("{address}{}lang={l}", if address.contains('?') { '&' } else { '?' }));
        // The three screens at the same time.
        let these: Vec<_> = thread::scope(|s| {
            let all: Vec<_> = SCREENS.iter().map(|(screen, w, h, touch)| {
                let name = lang.map_or(screen.to_string(), |l| format!("{l} {screen}"));
                let address = &address;
                s.spawn(move || (name.clone(), visit(o, address, &name, (*w, *h, *touch))))
            }).collect();
            all.into_iter().map(|t| t.join().map_err(|_| "the check stopped".to_string())).collect::<Result<_>>()
        })?;
        visits.extend(these);
    }
    let (mut failed, mut unsure, mut cells) = (vec![], vec![], vec![]);
    let add = |all: &mut Vec<(String, Vec<String>)>, what: String, name: &str| match all.iter_mut().find(|(w, _)| *w == what) {
        Some((_, names)) => names.push(name.into()),
        None => all.push((what, vec![name.into()])),
    };
    for (name, visit) in visits {
        let visit = visit.map_err(|e| format!("{name}: {e}"))?;
        visit.failed.into_iter().for_each(|f| add(&mut failed, f, &name));
        visit.unsure.into_iter().for_each(|f| add(&mut unsure, f, &name));
        for (label, picture) in visit.pictures {
            // Every screen in a square of one size.
            const SIDE: usize = 420;
            let (w, h) = if picture.width > picture.height { (SIDE, SIDE * picture.height / picture.width) } else { (SIDE * picture.width / picture.height, SIDE) };
            let mut square = Picture::new(SIDE, SIDE, [40, 40, 40, 255]);
            square.lay(&picture.sized(w, h), (SIDE - w) / 2, (SIDE - h) / 2);
            cells.push(Cell { label, picture: square, other: false });
        }
    }
    let sheet = o.out.join("sheet.jpg");
    picture::sheet(&cells, 3).save(&sheet)?;
    println!("{}: look at every picture", sheet.display());
    let list = |all: &[(String, Vec<String>)]| all.iter().map(|(what, names)| format!("- {}: {what}", names.join(", "))).collect::<Vec<_>>().join("\n");
    if !unsure.is_empty() {
        println!("not certain:\n{}", list(&unsure));
    }
    if failed.is_empty() {
        println!("nothing is broken. Whether it is fun needs people");
        return Ok(());
    }
    Err(format!("{} to fix:\n{}", crate::film::plan::count(failed.len(), "problem"), list(&failed)))
}
