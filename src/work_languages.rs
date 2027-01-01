use crate::Result;
use crate::library::field;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

const LANGS: [&str; 7] = ["en", "zh-Hans", "zh-Hant", "es", "pt-BR", "id", "hi"];
const IDS: [&str; 4] = ["eventId", "videoId", "gameId", "labId"];

pub fn empty() -> Value {
    json!({"eventId": null,"videoId": null,"gameId": null,"labId": null})
}

pub fn context_valid(context: &Value) -> bool {
    context.as_object().is_some_and(|o| {
        o.len() == 4
            && IDS.iter().all(|key| {
                o.get(*key).is_some_and(|v| {
                    v.is_null()
                        || v.as_str().is_some_and(|s| {
                            s.len() <= 300
                                && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                                && s.bytes()
                                    .all(|b| b.is_ascii_alphanumeric() || b"_.:/-".contains(&b))
                        })
                })
            })
    })
}

// A translated title is data, never a path. create_dir below refuses existing folders.
pub fn destination(brief: &Value, id: &str) -> Result<PathBuf> {
    let root = PathBuf::from("eonmakers-contributions");
    match std::fs::create_dir(&root) {
        Ok(()) => (),
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && root.symlink_metadata().is_ok_and(|m| m.is_dir()) =>
        {}
        Err(e) => return Err(format!("Cannot create a safe contribution directory: {e}")),
    }
    let mut slug = field(brief, "title")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .take(10)
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase();
    slug.truncate(80);
    let slug = slug.trim_matches('-');
    let fallback = match field(brief, "kind") {
        "game" => "new-game",
        "lab" => "new-lab",
        "film" => "new-film",
        _ => "new-project",
    };
    let name = if slug.bytes().any(|b| b.is_ascii_alphabetic()) {
        slug
    } else {
        fallback
    };
    let path = root.join(name);
    if path.try_exists().map_err(|e| e.to_string())? {
        return Ok(root.join(format!("{name}-{}", &id[..8])));
    }
    Ok(path)
}

pub fn check(item: &Value, requested: Option<&str>, wrong: &mut Vec<String>) {
    let data = &item["data"];
    let kind = field(data, "kind");
    if !matches!(kind, "film" | "game" | "lab") || data["run"]["site"].is_string() {
        return;
    }
    let name = field(item, "item");
    let film = kind == "film";
    let mut error = |message: String| wrong.push(format!("{name}: {message}"));
    if film && data.get("children").is_some() {
        let mut seen = BTreeSet::new();
        if !data["children"].as_array().is_some_and(|children| {
            children.iter().all(|v| {
                v.as_str().is_some_and(|id| {
                    matches!(super::split(id), Ok(("game" | "lab", _))) && seen.insert(id)
                })
            })
        }) {
            error("list each child once as game/id or lab/id".into());
        }
    }
    for lang in LANGS {
        if field(&item["words"][lang], "title").trim().is_empty() {
            error(format!("provide a title in words/{lang}.json"));
        }
        if film
            && !field(&data["captions"], lang)
                .to_ascii_lowercase()
                .ends_with(".vtt")
        {
            error(format!("provide WebVTT captions for {lang}"));
        }
    }
    let files = if film {
        &data["video"]
    } else {
        &data["run"]["page"]
    };
    let mut single = Map::new();
    if files.is_string() {
        single.insert(
            data["audioLang"].as_str().unwrap_or("en").into(),
            files.clone(),
        );
    }
    let versions = files.as_object().unwrap_or(&single);
    for lang in [Some("en"), requested, data["audioLang"].as_str()]
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>()
    {
        if !versions.contains_key(lang) {
            error(format!("missing {lang} playback file"));
        }
    }
    let mut hashes = BTreeSet::new();
    for (lang, path) in versions {
        let filename = path.as_str().unwrap_or_default().to_ascii_lowercase();
        let suffix = if film { ".mp4" } else { ".html" };
        if !filename.ends_with(suffix) {
            error(format!("{lang} playback needs a {suffix} file"));
        }
        let file = item["files"]["files"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|f| f["path"] == *path && f["role"] == "finished");
        if let Some(f) = file {
            if !hashes.insert(field(f, "sha256")) {
                error("language versions must have distinct content".into());
            }
        } else {
            error(format!("missing finished playback file for {lang}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unique_games_and_labs_can_be_children() {
        let mut item = json!({"item":"film/tide","data":{"kind":"film"}});
        for (ids, valid) in [
            (json!([]), true),
            (json!(["game/orbit", "lab/gravity"]), true),
            (json!(["film/loop"]), false),
            (json!(["game/x", "game/x"]), false),
        ] {
            item["data"]["children"] = ids;
            let mut wrong = vec![];
            check(&item, None, &mut wrong);
            assert_eq!(!wrong.iter().any(|s| s.contains("child")), valid);
        }
    }

    #[test]
    fn complete_origin_and_two_distinct_playback_files() {
        assert!(context_valid(&empty()));
        assert!(!context_valid(&json!({"eventId": "earth"})));
        let mut item = json!({
            "item":"lab/solar",
            "data":{"kind":"lab","run":{"page":{"en":"page/en.html","es":"page/es.html"}}},
            "words":{},
            "files":{"files":[{"path":"page/en.html","role":"finished","sha256":"a"},
                              {"path":"page/es.html","role":"finished","sha256":"b"}]}
        });
        for lang in LANGS {
            item["words"][lang] = json!({"title":"Solar"});
        }
        let mut wrong = vec![];
        check(&item, Some("es"), &mut wrong);
        assert!(wrong.is_empty(), "{wrong:?}");
        item["files"]["files"][1]["sha256"] = json!("a");
        check(&item, Some("es"), &mut wrong);
        assert!(wrong.iter().any(|s| s.contains("distinct")));
        item["data"]["run"]["page"] = json!({"es":"page/es.html"});
        wrong.clear();
        check(&item, Some("es"), &mut wrong);
        assert!(wrong.iter().any(|s| s.contains("missing en")));
    }
}
