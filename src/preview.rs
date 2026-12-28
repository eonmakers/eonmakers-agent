//! `eon work preview`: a contribution folder in the browser, each item by itself as a visitor will see it.
//! It reads the folder again whenever something in it changes.
use crate::api::random_hex;
use crate::lab::kind;
use crate::web::{self, Reply, Request, Tool, real, text};
use crate::work::{Package, split};
use crate::Result;
use serde_json::{Value, json};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

pub fn run(folder: &Path, web: &web::Options) -> Result<()> {
    let folder = home(folder)?;
    if web.serving() {
        return web.serve(Preview { folder: Mutex::new(folder), secret: random_hex(16)? });
    }
    let name = text(&folder)?;
    web::show("preview", web, &["work".into(), "preview".into(), name.into()], Some(&json!({ "folder": name })))
}

fn home(folder: &Path) -> Result<PathBuf> {
    let folder = real(folder)?;
    if folder.join("contribution.json").is_file() { Ok(folder) } else { Err(format!("{} has no contribution.json. Start one with: eon work new", folder.display())) }
}

struct Preview {
    folder: Mutex<PathBuf>,
    /// Part of the address of the sealed pages. Another site cannot guess it, so it cannot read them.
    secret: String,
}

/// Changes when a file is added, removed or written.
fn stamp(folder: &Path, deep: usize) -> (u64, u128) {
    let mut all = (0u64, 0u128);
    for entry in fs::read_dir(folder).into_iter().flatten().flatten().filter(|_| deep < 12) {
        let Ok(about) = entry.metadata() else { continue };
        let (count, time) = if about.is_dir() { stamp(&entry.path(), deep + 1) } else {
            (1, about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis()))
        };
        // The sum also sees an older file put back in the place of a newer one.
        all = (all.0 + count, all.1.wrapping_add(time));
    }
    all
}

impl Preview {
    /// A file of one item, from an address like `lab/tide-clock/page/index.html`.
    fn file(&self, folder: &Path, rest: &str) -> Option<PathBuf> {
        let path = percent_encoding::percent_decode_str(rest).decode_utf8_lossy().into_owned();
        let mut parts = path.splitn(3, '/');
        let item = format!("{}/{}", parts.next()?, parts.next()?);
        let inner = parts.next().filter(|p| !p.is_empty() && Path::new(p).components().all(|c| matches!(c, Component::Normal(_))))?;
        split(&item).ok()?;
        let file = folder.join("items").join(item).join(inner);
        // A link could lead out of the folder.
        let whole = fs::canonicalize(&file).ok()?;
        (whole.is_file() && whole.starts_with(fs::canonicalize(folder).ok()?)).then_some(file)
    }

    fn look(&self, folder: &Path) -> Result<Value> {
        let (count, time) = stamp(folder, 0);
        let mut said = json!({ "folder": folder.display().to_string(), "stamp": format!("{count}-{time}"), "play": format!("/play/{}/", self.secret), "problems": [], "items": [], "summary": "" });
        match Package::look(folder, true) {
            Err(problem) => said["problems"] = json!([problem]),
            Ok((package, problems)) => {
                let changes = &package.body["contribution"]["items"];
                said["buildNotes"] = json!(crate::work::notes(&package.body["contribution"]["buildSteps"]));
                said["summary"] = package.body["contribution"]["summary"].clone();
                said["problems"] = json!(problems);
                said["removed"] = changes.as_array().into_iter().flatten().filter(|c| c["change"] == "remove").map(|c| c["item"].clone()).collect();
                said["items"] = package.body["items"].as_array().into_iter().flatten().map(|i| {
                    let change = changes.as_array().into_iter().flatten().find(|c| c["item"] == i["item"]).map_or(Value::Null, |c| c["change"].clone());
                    let item = i["item"].as_str().unwrap_or_default();
                    let files: Vec<Value> = i["files"]["files"].as_array().into_iter().flatten()
                        .map(|f| json!({ "path": f["path"], "role": f["role"], "bytes": f["bytes"], "here": self.file(folder, &format!("{item}/{}", f["path"].as_str().unwrap_or_default())).is_some() })).collect();
                    json!({ "item": item, "change": change, "data": i["data"], "words": i["words"], "files": files })
                }).collect();
            }
        }
        Ok(said)
    }
}

impl Tool for Preview {
    fn reply(&self, request: &Request) -> Result<Reply> {
        let mut folder = self.folder.lock().map_err(|e| e.to_string())?;
        if request.method != "GET" {
            if request.path != "/api/open" {
                return Ok(Reply::Missing);
            }
            *folder = home(Path::new(request.body["folder"].as_str().ok_or("name a folder")?))?;
            return Ok(Reply::Json(200, json!({ "ok": true })));
        }
        let folder = folder.clone();
        Ok(match request.path.as_str() {
            "/" => Reply::Bytes("text/html; charset=utf-8", Arc::new(include_bytes!("preview.html").to_vec())),
            "/api/look" => Reply::Json(200, self.look(&folder)?),
            "/api/stamp" => {
                let (count, time) = stamp(&folder, 0);
                Reply::Json(200, json!({ "stamp": format!("{count}-{time}"), "folder": folder.display().to_string() }))
            }
            // Every file as EonMakers serves it: sealed, so that a page never becomes a part of this tool.
            path => {
                let here = format!("/play/{}/", self.secret);
                match path.strip_prefix(&here).and_then(|rest| self.file(&folder, rest)) {
                    Some(file) => Reply::Sealed(kind(&file), file, here),
                    None => Reply::Missing,
                }
            }
        })
    }
    fn state(&self) -> (String, bool) {
        (self.folder.lock().map(|f| f.display().to_string()).unwrap_or_default(), false)
    }
}
