//! The guides are checked against the program they describe.
mod common;
use common::*;
use std::fs;

fn guides() -> Vec<(String, String)> {
    let place = Place::new("list");
    let list = place.eon(&["guide"]).good();
    let topics: Vec<_> = list.lines().skip(2).map(|l| l.split(':').next().unwrap().to_string()).collect();
    assert_eq!(topics.len(), fs::read_dir("guides").unwrap().count(), "every guide file is listed");
    topics.into_iter().map(|t| { let text = place.eon(&["guide", &t]).good(); (t, text) }).collect()
}

/// Words of a shell command, with double quotes.
fn words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut any) = (vec![], String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => { quoted = !quoted; any = true; }
            c if c.is_whitespace() && !quoted => { if any { words.push(std::mem::take(&mut word)); any = false; } }
            c => { word.push(c); any = true; }
        }
    }
    if any { words.push(word); }
    words
}

#[test]
fn every_command_in_a_guide_works() {
    let mut tried = 0;
    for (topic, text) in guides() {
        for block in text.split("```sh\n").skip(1) {
            let block = block.split("```").next().unwrap();
            for command in format!("\n{block}").split("\neon ").skip(1) {
                let args = words(command);
                let place = Place::new(&format!("guide-{topic}-{tried}"));
                for (i, arg) in args.iter().enumerate() {
                    if ["--text-file", "--prompt-file", "--voice", "--voice-text-file", "--voice-description-file", "--image"].contains(&arg.as_str()) {
                        place.write(&args[i + 1], "words");
                    }
                }
                let making = args[0] == "media" && ["video", "speech", "music", "sound"].contains(&args[1].as_str());
                let mut all: Vec<_> = args.iter().map(String::as_str).collect();
                all.push(if making { "--dry-run" } else { "--help" });
                place.eon(&all).good();
                tried += 1;
            }
        }
    }
    assert!(tried >= 11, "only {tried} commands were found");
}

#[test]
fn guides_stay_short_and_point_to_each_other() {
    let guides = guides();
    let skill = fs::read_to_string("skills/eonmakers/SKILL.md").unwrap();
    assert!(skill.len() <= 1200, "the entry skill is loaded in every session: {} bytes", skill.len());
    assert!(skill.starts_with("---\nname: eonmakers\ndescription: "));
    for (topic, text) in &guides {
        assert!(text.len() <= 6000, "{topic} is {} bytes", text.len());
    }
    for text in guides.iter().map(|g| &g.1).chain([&skill]) {
        for named in text.split("eon guide ").skip(1) {
            let named: String = named.chars().take_while(|c| c.is_ascii_lowercase() || *c == '-').collect();
            assert!(named.is_empty() || guides.iter().any(|(t, _)| *t == named), "no guide called {named}");
        }
        let lower = text.to_lowercase();
        for private in ["comfy", "workflow", "safetensors", "lora", "colab", "gpu", "codecopsd", "python", "accent", "/users/", "192.168"] {
            assert!(!lower.contains(private), "a guide mentions {private}");
        }
    }
}
