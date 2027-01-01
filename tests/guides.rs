//! The guides are checked against the program they describe.
mod common;
use common::*;
use std::fs;

fn guides(name: &str) -> Vec<(String, String)> {
    let place = Place::new(name);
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
    // In the manual, some commands are inside numbered steps.
    let manual = fs::read_to_string("MANUAL.md").unwrap().lines().map(str::trim_start).collect::<Vec<_>>().join("\n");
    for (topic, text) in guides("list-commands").into_iter().chain([("manual".to_string(), manual)]) {
        for block in text.split("```sh\n").skip(1) {
            let block = block.split("```").next().unwrap();
            for command in format!("\n{block}").split("\neon ").skip(1) {
                let args = words(command);
                let place = Place::new(&format!("guide-{topic}-{tried}"));
                for (i, arg) in args.iter().enumerate() {
                    if ["--text-file", "--prompt-file", "--voice", "--voice-text-file", "--voice-description-file", "--image", "--feeling"].contains(&arg.as_str()) {
                        place.write(&args[i + 1], "words");
                    }
                }
                let making = args[0] == "media" && ["video", "image", "speech", "music", "sound"].contains(&args[1].as_str());
                let mut all: Vec<_> = args.iter().map(String::as_str).collect();
                let last = if making { "--dry-run" } else { "--help" };
                if !all.contains(&last) { all.push(last); }
                place.eon(&all).good();
                tried += 1;
            }
        }
    }
    assert!(tried >= 11, "only {tried} commands were found");
}

#[test]
fn the_plan_in_the_guide_is_good() {
    let place = Place::new("guide-plan");
    let text = place.eon(&["guide", "film-plan"]).good();
    place.write("plan.json", text.split("```json\n").nth(1).unwrap().split("```").next().unwrap());
    let said = place.eon(&["film", "check", "plan.json"]).good();
    assert_eq!(said.lines().count(), 1, "the example needs no notes: {said}");
}

#[test]
fn guides_stay_short_and_point_to_each_other() {
    let guides = guides("list-words");
    let skill = fs::read_to_string("skills/eonmakers/SKILL.md").unwrap();
    assert!(skill.len() <= 1200, "the entry skill is loaded in every session: {} bytes", skill.len());
    assert!(skill.starts_with("---\nname: eonmakers\ndescription: "));
    for (topic, text) in &guides {
        assert!(text.len() <= 6000, "{topic} is {} bytes", text.len());
    }
    let entry = ("skill".to_string(), skill);
    for (topic, text) in guides.iter().chain([&entry]) {
        for named in text.split("eon guide ").skip(1) {
            let named: String = named.chars().take_while(|c| c.is_ascii_lowercase() || *c == '-').collect();
            assert!(named.is_empty() || guides.iter().any(|(t, _)| *t == named), "no guide called {named}");
        }
        let lower = text.to_lowercase();
        for private in ["comfy", "workflow", "safetensors", "lora", "colab", "gpu", "codecopsd", "python", "accent", "/users/", "192.168"] {
            // On a whiteboard, accent is the name of a colour. Blender's scripts are Python.
            assert!(!lower.contains(private) || [("board", "accent"), ("model-blender", "python")].contains(&(topic.as_str(), private)), "{topic} mentions {private}");
        }
    }
}

#[test]
fn local_image_order_and_explicit_choice_are_consistent() {
    let place = Place::new("image-order");
    let image = place.eon(&["guide", "image"]).good();
    let media = place.eon(&["guide", "media"]).good();
    let topics = place.eon(&["guide"]).good();
    place.eon(&["skills", "install", "--agent", "codex"]).good();
    let skill = place.read(".agents/skills/eonmakers/SKILL.md");
    for text in [&image, &media, &topics, &skill] {
        let codex = text.find("Codex CLI").unwrap();
        let agy = text.find("agy CLI").unwrap();
        let flux = text.find("FLUX API").unwrap();
        assert!(codex < agy && agy < flux, "{text}");
    }
    assert!(skill.contains("explicit tool or model without substitution"));
    assert!(image.contains("use only that choice") && image.contains("wait for their decision"));
    assert!(image.contains("stop on success") && image.contains("ntense/image"));
    let request = place.eon(&["media", "image", "--prompt", "A boat", "--out", "boat", "--dry-run"]).good();
    let body: serde_json::Value = serde_json::from_str(&request).unwrap();
    assert_eq!(body["model"], "ntense/image");
    let explicit = place.eon(&["media", "image", "--prompt", "A boat", "--out", "boat", "--model", "custom/image", "--dry-run"]).good();
    let body: serde_json::Value = serde_json::from_str(&explicit).unwrap();
    assert_eq!(body["model"], "custom/image");
}

#[test]
fn the_readme_needs_no_commands_and_its_links_work() {
    let [readme, manual, agents] = ["README.md", "MANUAL.md", "AGENTS.md"].map(|f| fs::read_to_string(f).unwrap());
    for technical in ["```sh", "`eon", "PATH", "terminal", " --"] {
        assert!(!readme.contains(technical), "the README is for everyone, but has {technical}");
    }
    let headings = |text: &str| text.lines().filter_map(|l| l.strip_prefix("## ")).map(|h| h.to_lowercase().replace(' ', "-").replace([',', '.'], "")).collect::<Vec<_>>();
    for (name, text) in [("README.md", &readme), ("MANUAL.md", &manual), ("AGENTS.md", &agents)] {
        for link in text.split("](").skip(1).map(|l| l.split(')').next().unwrap()).filter(|l| !l.starts_with("http") && !l.starts_with("mailto:")) {
            let (file, part) = link.split_once('#').unwrap_or((link, ""));
            let file = if file.is_empty() { name } else { file };
            let Ok(there) = fs::read_to_string(file) else { panic!("{name} links to {link}") };
            assert!(part.is_empty() || headings(&there).iter().any(|h| h == part), "{file} has no part called {part}");
        }
    }
}

#[test]
fn a_new_user_is_led_and_keeps_the_decisions() {
    let start = Place::new("start").eon(&["guide", "start"]).good();
    let skill = fs::read_to_string("skills/eonmakers/SKILL.md").unwrap();
    let agents = fs::read_to_string("AGENTS.md").unwrap();
    for text in [&start, &skill, &agents] {
        assert!(text.contains("two or three numbered") && text.contains("`eon login`") && text.contains("Only the user may"), "{text}");
    }
    assert!(skill.contains("eon guide start") && start.contains("Never request, read or display a key"));
}
