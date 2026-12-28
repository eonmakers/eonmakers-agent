//! Read only explicitly selected contribution usage exports. Never upload raw events.
use crate::Result;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

type Totals = BTreeMap<(String, String), [u64; 5]>;
fn name(value: &str) -> Result<String> {
    if value.len() > 160
        || value.contains("..")
        || value.contains("//")
        || value.contains('@')
        || value.contains(':')
        || [
            "sk-",
            "eon-",
            "vid-",
            "ghp_",
            "github_pat_",
            "AKIA",
            "Bearer",
        ]
        .iter()
        .any(|prefix| value.starts_with(prefix))
        || !value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/@+-".contains(&b))
    {
        return Err("Expected a provider and model ID".into());
    }
    Ok(value.into())
}
fn count(v: &Value) -> Result<u64> {
    if v.is_null() {
        return Ok(0);
    }
    v.as_u64()
        .filter(|n| *n <= 1_000_000_000_000)
        .ok_or("Invalid token count".into())
}
fn add(totals: &mut Totals, p: &str, m: &str, values: [u64; 5]) -> Result<()> {
    if values[4] > values[3] {
        return Err("Include reasoning in output tokens".into());
    }
    let row = totals.entry((name(p)?, name(m)?)).or_default();
    for (total, n) in row.iter_mut().zip(values) {
        *total = total
            .checked_add(n)
            .filter(|n| *n <= 1_000_000_000_000)
            .ok_or("Too many tokens")?;
    }
    if totals.len() > 100 {
        return Err("Too many models".into());
    }
    Ok(())
}
fn openai(v: &Value) -> Result<[u64; 5]> {
    let chat = v["prompt_tokens"].is_number();
    let (input, output, cache, reasoning) = if chat {
        (
            &v["prompt_tokens"],
            &v["completion_tokens"],
            &v["prompt_tokens_details"]["cached_tokens"],
            &v["completion_tokens_details"]["reasoning_tokens"],
        )
    } else {
        (
            &v["input_tokens"],
            &v["output_tokens"],
            if v["cached_input_tokens"].is_number() {
                &v["cached_input_tokens"]
            } else {
                &v["input_tokens_details"]["cached_tokens"]
            },
            if v["reasoning_output_tokens"].is_number() {
                &v["reasoning_output_tokens"]
            } else {
                &v["output_tokens_details"]["reasoning_tokens"]
            },
        )
    };
    if input.is_null() || output.is_null() {
        return Err("Missing input or output counts".into());
    }
    let cached = count(cache)?;
    Ok([
        count(input)?
            .checked_sub(cached)
            .ok_or("Cached tokens exceed input")?,
        cached,
        0,
        count(output)?,
        count(reasoning)?,
    ])
}

fn parse(text: &str, totals: &mut Totals) -> Result<()> {
    let rows = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(rows)) => rows,
        Ok(row) => vec![row],
        Err(_) => text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(serde_json::from_str)
            .collect::<std::result::Result<Vec<Value>, _>>()
            .map_err(|_| "Expected contribution JSON or JSONL")?,
    };
    let mut found = false;
    let mut context = String::new();
    let mut previous = [0u64; 5];
    let mut messages = BTreeMap::new();
    for row in &rows {
        if let Some(models) = row["models"].as_array() {
            for m in models {
                if m["input"].is_null() || m["output"].is_null() {
                    return Err("Missing input or output counts".into());
                }
                add(
                    totals,
                    m["provider"].as_str().unwrap_or(""),
                    m["model"].as_str().unwrap_or(""),
                    [
                        count(&m["input"])?,
                        count(&m["cached"])?,
                        count(&m["cacheWrite"])?,
                        count(&m["output"])?,
                        count(&m["reasoning"])?,
                    ],
                )?;
                found = true;
            }
            continue;
        }
        let payload = &row["payload"];
        if row["type"] == "turn_context" {
            context = payload["model"].as_str().unwrap_or("").into();
            continue;
        }
        if payload["type"] == "token_count" {
            let total = &payload["info"]["total_token_usage"];
            if total.is_null() {
                continue;
            }
            let current = openai(total)?;
            let mut delta = [0; 5];
            for i in 0..5 {
                delta[i] = current[i]
                    .checked_sub(previous[i])
                    .ok_or("Use one complete Codex session per file")?;
            }
            previous = current;
            if delta != [0; 5] {
                add(totals, "openai", &context, delta)?;
            }
            found = true;
            continue;
        }
        let msg = if row["message"].is_object() {
            &row["message"]
        } else {
            row
        };
        if let Some(id) = msg["id"].as_str().filter(|_| msg["usage"].is_object()) {
            messages.insert(id, msg);
        } else if msg["usage"].is_object()
            || msg["usageMetadata"].is_object()
            || msg["tokens"].is_object()
        {
            record(totals, msg)?;
            found = true;
        }
    }
    for msg in messages.values() {
        record(totals, msg)?;
        found = true;
    }
    if !found {
        return Err("No measured usage. Use a contribution-only export or omit --usage.".into());
    }
    Ok(())
}
fn record(t: &mut Totals, m: &Value) -> Result<()> {
    let provider = m["provider"].as_str();
    let model = m["model"]
        .as_str()
        .or(m["modelVersion"].as_str())
        .unwrap_or("");
    let u = &m["usage"];
    let g = &m["usageMetadata"];
    let o = &m["tokens"];
    if g["promptTokenCount"].is_number() {
        let cached = count(&g["cachedContentTokenCount"])?;
        let reasoning = count(&g["thoughtsTokenCount"])?;
        add(
            t,
            provider.unwrap_or("google"),
            model.trim_start_matches("models/"),
            [
                count(&g["promptTokenCount"])?
                    .checked_sub(cached)
                    .ok_or("Cached tokens exceed input")?,
                cached,
                0,
                count(&g["candidatesTokenCount"])? + reasoning,
                reasoning,
            ],
        )
    } else if o["input"].is_number() && o["output"].is_number() && m["modelID"].is_string() {
        let reasoning = count(&o["reasoning"])?;
        add(
            t,
            m["providerID"].as_str().unwrap_or(""),
            m["modelID"].as_str().unwrap_or(""),
            [
                count(&o["input"])?,
                count(&o["cache"]["read"])?,
                count(&o["cache"]["write"])?,
                count(&o["output"])? + reasoning,
                reasoning,
            ],
        )
    } else if model.starts_with("claude")
        || u["cache_read_input_tokens"].is_number()
        || u["cache_creation_input_tokens"].is_number()
    {
        if u["input_tokens"].is_null() || u["output_tokens"].is_null() {
            return Err("Missing Claude usage counts".into());
        }
        add(
            t,
            provider.unwrap_or("anthropic"),
            model,
            [
                count(&u["input_tokens"])?,
                count(&u["cache_read_input_tokens"])?,
                count(&u["cache_creation_input_tokens"])?,
                count(&u["output_tokens"])?,
                0,
            ],
        )
    } else {
        add(t, provider.unwrap_or("openai"), model, openai(u)?)
    }
}

pub fn report(paths: &[PathBuf]) -> Result<Value> {
    let mut seen = BTreeSet::new();
    let mut totals = Totals::new();
    for path in paths {
        let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
            return Err("Choose a regular usage file under 64 MB".into());
        }
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        if !seen.insert(super::digest(text.as_bytes())) {
            return Err("Duplicate usage export".into());
        }
        parse(&text, &mut totals)?;
    }
    let models:Vec<_>=totals.into_iter().map(|((provider,model),[input,cached,write,output,reasoning])|
        json!({"provider":provider,"model":model,"input":input,"cached":cached,"cacheWrite":write,"output":output,"reasoning":reasoning})).collect();
    Ok(json!({"models":models}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_events_are_deduplicated_without_uploading_messages() {
        let mut t = Totals::new();
        let turn = json!({"type":"turn_context","payload":{"model":"sample"}});
        let event = json!({"payload":{"type":"token_count","info":{"total_token_usage":{
            "input_tokens":100,"cached_input_tokens":30,"output_tokens":20,"reasoning_output_tokens":5}}}});
        parse(&format!("{turn}\n{event}\n{event}"), &mut t).unwrap();
        assert_eq!(t.values().next(), Some(&[70, 30, 0, 20, 5]));
        let msg = json!({"message":{"id":"test","model":"claude-example","content":"private",
           "usage":{"input_tokens":5,"cache_read_input_tokens":20,"cache_creation_input_tokens":1,"output_tokens":2}}});
        parse(&format!("{msg}\n{msg}"), &mut t).unwrap();
        assert_eq!(
            t[&("anthropic".into(), "claude-example".into())],
            [5, 20, 1, 2, 0]
        );
        assert!(!format!("{t:?}").contains("private"));
    }
    #[test]
    fn other_providers_and_invalid_counts() {
        let mut t = Totals::new();
        parse(&json!([{"modelVersion":"gemini","usageMetadata":{"promptTokenCount":20,"cachedContentTokenCount":10,
             "candidatesTokenCount":4,"thoughtsTokenCount":3}},
             {"model":"sample","usage":{"prompt_tokens":4,"completion_tokens":5}},
             {"providerID":"x","modelID":"y","tokens":{"input":2,"output":3,"reasoning":4}},
             {"models":[{"provider":"z","model":"a","input":1,"output":1}]}]).to_string(),&mut t).unwrap();
        assert_eq!(t.len(), 4);
        assert_eq!(t[&("google".into(), "gemini".into())], [10, 10, 0, 7, 3]);
        assert!(
            parse(
                &json!({"models":[{"provider":"z","model":"a","input":-1,"output":1}]}).to_string(),
                &mut t
            )
            .is_err()
        );
    }
}
