//! Checks a plan against `plan.schema.json`: names, types and limits. It knows the parts of JSON Schema that file uses.
use crate::Result;
use fancy_regex::Regex;
use serde_json::{Map, Value};
use std::sync::LazyLock;

pub static FILM: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("plan.schema.json")).expect("the plan schema is valid"));

/// Every problem in the plan, each with where it is.
pub fn problems(root: &Value, plan: &Value) -> Vec<String> {
    let mut found = vec![];
    check(root, root, plan, "", &mut found);
    found
}

fn check(root: &Value, schema: &Value, value: &Value, at: &str, found: &mut Vec<String>) {
    if let Some(name) = schema["$ref"].as_str() {
        return check(root, &root["$defs"][name], value, at, found);
    }
    let here = if at.is_empty() { "the plan" } else { at };
    let mut wrong = |what: String| found.push(format!("{here}: {what}"));
    if let Some(choices) = schema["oneOf"].as_array() {
        // Each kind of audio names its modes.
        let modes = |s: &Value| s["properties"]["mode"]["enum"].as_array().cloned().unwrap_or_default();
        return match choices.iter().find(|s| modes(s).contains(&value["mode"])) {
            Some(chosen) => check(root, chosen, value, at, found),
            None => wrong(format!("mode must be one of {}", list(&choices.iter().filter_map(|s| modes(s).into_iter().next()).collect::<Vec<_>>()))),
        };
    }
    if let Some(only) = schema.get("const") && only != value {
        return wrong(format!("must be {only}"));
    }
    if let Some(choices) = schema["enum"].as_array() && !choices.contains(value) {
        return wrong(format!("must be one of {}", list(choices)));
    }
    let kind = schema["type"].as_str().unwrap_or("");
    let fits = match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "number" => value.is_number(),
        "integer" => value.as_f64().is_some_and(|n| n.fract() == 0.0),
        _ => true,
    };
    if !fits {
        return wrong(format!("must be {} {kind}", if matches!(kind, "object" | "array" | "integer") { "an" } else { "a" }));
    }
    if let Some(n) = value.as_f64() {
        let limit = |name: &str| schema[name].as_f64();
        if limit("minimum").is_some_and(|m| n < m) || limit("maximum").is_some_and(|m| n > m) || limit("exclusiveMinimum").is_some_and(|m| n <= m) {
            let from = limit("minimum").map(|m| m.to_string()).or(limit("exclusiveMinimum").map(|m| format!("more than {m}"))).unwrap_or_default();
            wrong(match limit("maximum") {
                Some(to) => format!("{value} is outside {from} to {to}"),
                None => format!("{value} is under {from}"),
            });
        }
    }
    let (least, most) = match kind { "string" => ("minLength", "maxLength"), "array" => ("minItems", "maxItems"), _ => ("", "maxProperties") };
    let size = match value {
        Value::String(s) => s.chars().count(),
        Value::Array(a) => a.len(),
        Value::Object(o) => o.len(),
        _ => 0,
    };
    let unit = match kind { "string" => "characters", _ => "items" };
    if schema[least].as_u64().is_some_and(|m| (size as u64) < m) {
        wrong(if size == 0 { "is empty".into() } else { format!("needs at least {} {unit}", schema[least]) });
    }
    if schema[most].as_u64().is_some_and(|m| size as u64 > m) {
        wrong(format!("has {size} {unit}, and the most is {}", schema[most]));
    }
    match value {
        Value::String(text) => {
            if let Some(pattern) = schema["pattern"].as_str() && !Regex::new(pattern).is_ok_and(|r| r.is_match(text).unwrap_or(false)) {
                wrong(format!("\"{text}\" must be {}", schema["hint"].as_str().unwrap_or("1 to 64 letters, digits, - or _, starting with a letter or digit")));
            }
        }
        Value::Array(items) => {
            if schema["uniqueItems"] == true && items.iter().enumerate().any(|(i, v)| items[..i].contains(v)) {
                wrong("names the same thing twice".into());
            }
            for (i, item) in items.iter().enumerate() {
                let name = item["id"].as_str().map_or_else(|| i.to_string(), str::to_string);
                check(root, &schema["items"], item, &format!("{at}[{name}]"), found);
            }
        }
        Value::Object(fields) => {
            for name in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !fields.contains_key(name) {
                    wrong(format!("{name} is missing"));
                }
            }
            let empty = Map::new();
            let known = schema["properties"].as_object().unwrap_or(&empty);
            for (name, field) in fields {
                let inside = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
                match (known.get(name), &schema["additionalProperties"]) {
                    (Some(schema), _) => check(root, schema, field, &inside, found),
                    (None, Value::Bool(false)) => found.push(format!("{here}: there is no field called {name}")),
                    (None, other) => check(root, other, field, &inside, found),
                }
            }
        }
        _ => {}
    }
}

/// Accepted in plans made earlier, and not offered for new ones.
const OLD: [&str; 5] = ["qwen_tts", "minimax-music-3", "moss-soundeffect-v2", "r2v", "steps"];

/// Every field of a plan, or of one part such as `clips.shots`. One line for each object.
pub fn fields(root: &Value, part: Option<&str>) -> Result<String> {
    let mut lines = vec![];
    object(root, "", &mut lines);
    let inside = |at: &str, part: &str| at == part || at.strip_prefix(part).is_some_and(|rest| rest.starts_with('.'));
    let text: String = lines.iter().filter(|(at, _)| part.is_none_or(|p| inside(at, p))).map(|(at, line)| format!("{}: {line}\n", if at.is_empty() { "plan" } else { at })).collect();
    if text.is_empty() {
        let parts: Vec<_> = lines.iter().map(|l| l.0.as_str()).filter(|p| !p.is_empty()).collect();
        return Err(format!("choose one of: {}", parts.join(", ")));
    }
    Ok(format!("* must be given. [] is a list.\n\n{text}"))
}

fn object(schema: &Value, at: &str, lines: &mut Vec<(String, String)>) {
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    let mine = lines.len();
    lines.push((at.into(), String::new()));
    let mut said = vec![];
    for (name, field) in schema["properties"].as_object().into_iter().flatten().filter(|(name, _)| !OLD.contains(&name.as_str())) {
        let below = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
        let star = if required.contains(&name.as_str().into()) { "*" } else { "" };
        let kind = kind(field, &below, lines);
        said.push(if kind.is_empty() || kind == *name { format!("{name}{star}") } else { format!("{name}{star} {kind}") });
    }
    lines[mine].1 = said.join("; ");
}

/// What a field holds, in a few words. An object gets a line of its own.
fn kind(schema: &Value, below: &str, lines: &mut Vec<(String, String)>) -> String {
    let named = |s: &Value| s.as_str().map_or_else(|| s.to_string(), str::to_string);
    if let Some(name) = schema["$ref"].as_str() {
        return if name == "text" { String::new() } else { name.into() };
    }
    if let Some(only) = schema.get("const") {
        return only.to_string();
    }
    if let Some(choices) = schema["enum"].as_array() {
        return choices.iter().map(named).filter(|c| !OLD.contains(&c.as_str())).collect::<Vec<_>>().join("|");
    }
    if let Some(choices) = schema["oneOf"].as_array() {
        for choice in choices {
            let mode = choice["properties"]["mode"]["enum"].as_array().map_or(String::new(), |m| named(&m[0]));
            object(choice, &format!("{below}.{mode}"), lines);
        }
        return "{}".into();
    }
    let most = |name: &str| schema[name].as_u64().map_or(String::new(), |n| format!(" up to {n}"));
    match schema["type"].as_str().unwrap_or("") {
        "array" => format!("[{}]{}", kind(&schema["items"], below, lines), most("maxItems")),
        "object" if schema["properties"].is_object() => {
            object(schema, below, lines);
            "{}".into()
        }
        "object" => "{word: replacement}".into(),
        "string" => most("maxLength").trim_start().to_string(),
        "boolean" => "true|false".into(),
        _ => match (&schema["minimum"], &schema["maximum"]) {
            (Value::Null, Value::Null) => "number".into(),
            (from, Value::Null) => format!("{from} or more"),
            (Value::Null, to) => format!("up to {to}"),
            (from, to) => format!("{from}..{to}"),
        },
    }
}

fn list(values: &[Value]) -> String {
    values.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).collect::<Vec<_>>().join(", ")
}
