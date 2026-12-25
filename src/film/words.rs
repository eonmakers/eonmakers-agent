//! The words heard in a recording, from a speech recogniser that the user installs, compared with the script.
use super::plan::{Line, Plan};
use super::sound::{self, Sound};
use super::takes::save;
use crate::{Result, ffmpeg};
use serde_json::Value;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub from: f64,
    pub to: f64,
    pub text: String,
}

pub enum Ear {
    /// whisper.cpp with its model file.
    Cpp(PathBuf),
    /// OpenAI's command.
    Whisper,
}

pub const HOW: &str = "words were not checked. To check them, install whisper-cpp, download one of its models and set EON_WHISPER_MODEL to that file";

impl Ear {
    /// The recogniser on this computer, if there is one.
    pub fn find() -> Option<Ear> {
        let here = |tool: &str| std::process::Command::new(tool).arg("--help").output().is_ok();
        match env::var_os("EON_WHISPER_MODEL").filter(|m| !m.is_empty()) {
            Some(model) if here("whisper-cli") => Some(Ear::Cpp(model.into())),
            _ => here("whisper").then_some(Ear::Whisper),
        }
    }

    /// The words in a sound, with their times. `folder` holds files for a moment.
    pub fn hear(&self, sound: &Sound, language: &str, folder: &Path) -> Result<Vec<Word>> {
        let (full, plain, out) = (folder.join("eon-hear-full.wav"), folder.join("eon-hear.wav"), folder.join("eon-hear.json"));
        save(&full, &sound::wav(sound))?;
        let arg = |s: &str| OsString::from(s);
        let heard = ffmpeg::run("ffmpeg", [arg("-v"), arg("error"), arg("-nostdin"), arg("-y"), arg("-i"), full.clone().into(), arg("-ac"), arg("1"), arg("-ar"), arg("16000"), plain.clone().into()]).and_then(|_| match self {
            Ear::Cpp(model) => ffmpeg::run("whisper-cli", [arg("-m"), model.into(), arg("-l"), arg(language), arg("-ml"), arg("1"), arg("-sow"), arg("-oj"), arg("-of"), out.with_extension("").into(), arg("-f"), plain.clone().into()]),
            Ear::Whisper => ffmpeg::run("whisper", [plain.clone().into(), arg("--language"), arg(language), arg("--word_timestamps"), arg("True"), arg("--output_format"), arg("json"), arg("--output_dir"), folder.into()]),
        }).and_then(|_| fs::read(&out).map_err(|e| format!("{}: {e}", out.display())));
        [full, plain, out].iter().for_each(|p| drop(fs::remove_file(p)));
        read(&serde_json::from_slice(&heard?).map_err(|e| format!("the recogniser's answer is not valid: {e}"))?)
    }
}

/// Both tools' answers.
fn read(answer: &Value) -> Result<Vec<Word>> {
    let word = |from: Option<f64>, to: Option<f64>, text: &Value| Some(Word { from: from?, to: to?, text: text.as_str()?.trim().to_string() });
    let words: Vec<_> = if let Some(list) = answer["transcription"].as_array() {
        let at = |w: &Value, edge: &str| w["offsets"][edge].as_f64().map(|ms| ms / 1000.0);
        list.iter().filter_map(|w| word(at(w, "from"), at(w, "to"), &w["text"])).collect()
    } else {
        let parts = answer["segments"].as_array().ok_or("the recogniser gave no words")?;
        parts.iter().flat_map(|s| s["words"].as_array().into_iter().flatten()).filter_map(|w| word(w["start"].as_f64(), w["end"].as_f64(), &w["word"])).collect()
    };
    Ok(words.into_iter().filter(|w| !plain(&w.text).is_empty()).collect())
}

/// Letters and digits only, with short numbers spelled out.
pub fn plain(text: &str) -> Vec<char> {
    const SMALL: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let mut out = String::new();
    for part in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        match part.parse::<usize>() {
            Ok(n) if n < 20 => out += SMALL[n],
            Ok(n) if n < 100 => {
                out += TENS[n / 10 - 2];
                out += if n % 10 > 0 { SMALL[n % 10] } else { "" };
            }
            _ => out += part,
        }
    }
    out.chars().collect()
}
/// How alike two texts are, from 0 to 1: the letters they share in order.
fn alike(a: &[char], b: &[char]) -> f64 {
    let mut row = vec![0usize; b.len() + 1];
    for x in a {
        let mut corner = 0;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y { corner + 1 } else { above.max(row[j]) };
            corner = above;
        }
    }
    2.0 * row[b.len()] as f64 / (a.len() + b.len()).max(1) as f64
}

/// Where a line is said: the first and last word, and how well they match. The nearest to `planned` wins.
pub fn find(text: &str, words: &[Word], planned: f64) -> Option<(usize, usize, f64)> {
    let want = plain(text);
    let mut best: Option<(usize, usize, f64)> = None;
    for i in 0..words.len() {
        let mut got = vec![];
        for (j, word) in words.iter().enumerate().skip(i) {
            got.extend(plain(&word.text));
            if got.len() > want.len() * 3 / 2 + 6 {
                break;
            }
            // Whole hundredths, so that place decides between equal matches.
            let score = (alike(&want, &got) * 100.0).round() / 100.0;
            let better = best.is_none_or(|(b, _, s)| score > s || (score == s && (words[i].from - planned).abs() < (words[b].from - planned).abs()));
            if !want.is_empty() && score >= 0.6 && better {
                best = Some((i, j, score));
            }
        }
    }
    best
}

/// What differs between a clip's script and what is heard. Times are in seconds from the clip's start.
pub fn compare(plan: &Plan, lines: &[Line], words: &[Word]) -> Vec<String> {
    let (mut left, mut found) = (words.to_vec(), vec![]);
    let mut said: Vec<(&Line, String, usize)> = lines.iter().map(|l| (l, plan.spoken(l), 0)).collect();
    // The longest lines first, so that a short one does not take their words.
    said.sort_by_key(|(_, text, _)| std::cmp::Reverse(text.len()));
    // A second pass finds what is said twice.
    for pass in 0..2 {
        for (line, text, times) in &mut said {
            let least = if pass == 0 { 0.6 } else { 0.85 };
            if let Some((a, b, _)) = find(text, &left, line.start_frame as f64 / 24.0).filter(|m| m.2 >= least) {
                left.drain(a..=b);
                *times += 1;
            }
        }
    }
    said.sort_by_key(|(line, ..)| line.start_frame);
    for (line, text, times) in &said {
        match times {
            0 => found.push(format!("line {} is not heard: {text}", line.id)),
            1 => {}
            _ => found.push(format!("line {} is heard twice: {text}", line.id)),
        }
    }
    let rest: Vec<_> = left.iter().map(|w| w.text.as_str()).collect();
    if rest.len() > 1 || rest.first().is_some_and(|w| w.chars().count() > 3) {
        found.push(format!("words that are not in the script, from {:.1} s: {}", left[0].from, rest.join(" ")));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn words(text: &str) -> Vec<Word> {
        text.split(' ').enumerate().map(|(i, w)| Word { from: i as f64, to: i as f64 + 0.8, text: w.into() }).collect()
    }

    #[test]
    fn both_tools_are_read() {
        let one = [Word { from: 0.1, to: 0.4, text: "Six".into() }];
        assert_eq!(read(&json!({ "transcription": [{ "offsets": { "from": 100, "to": 400 }, "text": " Six" }, { "offsets": { "from": 400, "to": 500 }, "text": "." }] })).unwrap(), one);
        assert_eq!(read(&json!({ "segments": [{ "words": [{ "start": 0.1, "end": 0.4, "word": " Six" }] }] })).unwrap(), one);
        assert!(read(&json!({})).is_err());
    }

    #[test]
    fn a_line_is_found_where_it_is_said() {
        let heard = words("well each mark is one sheep and each mark is one sheep");
        assert_eq!(find("Each mark is 1 sheep.", &heard, 0.0).map(|m| (m.0, m.1)), Some((1, 5)));
        assert_eq!(find("Each mark is one sheep.", &heard, 8.0).map(|m| (m.0, m.1)), Some((7, 11)));
        assert_eq!(find("The boat has gone.", &heard, 0.0), None);
    }
}
