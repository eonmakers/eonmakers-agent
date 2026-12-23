mod common;
use common::*;
use std::fs;

const SKILL: &str = include_str!("../skills/eonmakers/SKILL.md");
const PLACES: [&str; 3] = [".agents/skills/eonmakers", ".claude/skills/eonmakers", ".gemini/config/skills/eonmakers"];

#[test]
fn install_status_update_and_uninstall_for_every_agent() {
    let place = Place::new("skills");
    place.write(".claude/skills/other/SKILL.md", "someone else's");
    assert_eq!(place.eon(&["skills", "status"]).good().matches("not installed").count(), 3);
    assert_eq!(place.eon(&["skills", "install"]).good().matches(": installed").count(), 3);
    for folder in PLACES {
        assert_eq!(place.read(&format!("{folder}/SKILL.md")), SKILL);
        assert_eq!(names(&place.path(folder)), [".eon.json", "SKILL.md"]);
    }
    assert_eq!(place.eon(&["skills", "install"]).good().matches("up to date").count(), 3);
    assert_eq!(place.eon(&["skills", "uninstall"]).good().matches("removed").count(), 3);
    for folder in PLACES {
        assert!(!place.path(folder).exists());
    }
    assert_eq!(place.read(".claude/skills/other/SKILL.md"), "someone else's");
}

#[test]
fn an_older_copy_is_updated_and_dropped_files_go() {
    let place = Place::new("old");
    let folder = PLACES[1];
    for name in ["SKILL.md", "gone.md"] {
        place.write(&format!("{folder}/{name}"), "old text");
    }
    let hash = sha256_of("old text");
    place.write(&format!("{folder}/.eon.json"), format!("{{\"files\":{{\"SKILL.md\":\"{hash}\",\"gone.md\":\"{hash}\"}}}}"));
    place.write(&format!("{folder}/notes.md"), "mine");
    assert!(place.eon(&["skills", "status", "--agent", "claude"]).good().contains("older version"));
    let done = place.eon(&["skills", "update"]).good();
    assert!(done.contains("Claude Code: updated") && done.matches("not installed").count() == 2, "{done}");
    assert_eq!(names(&place.path(folder)), [".eon.json", "SKILL.md", "notes.md"]);
    assert!(place.eon(&["skills", "uninstall"]).good().contains("were kept"));
    assert_eq!(names(&place.path(folder)), ["notes.md"]);
}

#[test]
fn an_interrupted_update_can_be_repeated() {
    let place = Place::new("cut");
    let folder = PLACES[0];
    place.write(&format!("{folder}/SKILL.md"), SKILL);
    place.write(&format!("{folder}/.eon.json"), format!("{{\"files\":{{\"SKILL.md\":\"{}\"}}}}", sha256_of("old text")));
    place.eon(&["skills", "install", "--agent", "codex"]).good();
    fs::remove_file(place.path(&format!("{folder}/SKILL.md"))).unwrap();
    place.eon(&["skills", "install", "--agent", "codex"]).good();
    assert_eq!(place.read(&format!("{folder}/SKILL.md")), SKILL);
}

#[test]
fn nothing_that_eon_did_not_write_is_changed() {
    let place = Place::new("foreign");
    place.write(&format!("{}/SKILL.md", PLACES[1]), "another skill");
    place.eon(&["skills", "install", "--agent", "claude"]).bad("Nothing was changed");
    place.eon(&["skills", "uninstall", "--agent", "claude"]).bad("Nothing was removed");
    assert_eq!(place.read(&format!("{}/SKILL.md", PLACES[1])), "another skill");

    place.eon(&["skills", "install", "--agent", "agy"]).good();
    let mine = format!("{}/SKILL.md", PLACES[2]);
    place.write(&mine, "my edits");
    assert!(place.eon(&["skills", "status", "--agent", "agy"]).good().contains("changed by hand: SKILL.md"));
    place.eon(&["skills", "update", "--agent", "agy"]).bad("changed by hand");
    place.eon(&["skills", "uninstall", "--agent", "agy"]).good();
    assert_eq!(place.read(&mine), "my edits");

    // A manifest cannot point outside its folder.
    place.write("precious.txt", "keep");
    let folder = PLACES[0];
    place.write(&format!("{folder}/.eon.json"), format!("{{\"files\":{{\"../../../precious.txt\":\"{}\"}}}}", sha256_of("keep")));
    place.eon(&["skills", "uninstall", "--agent", "codex"]).bad("damaged");
    assert_eq!(place.read("precious.txt"), "keep");
}

#[test]
fn a_project_shares_one_folder_between_codex_and_agy() {
    let place = Place::new("project");
    fs::create_dir(place.path("film")).unwrap();
    let done = place.eon(&["skills", "install", "--project", "film"]).good();
    assert!(done.contains("Codex and agy: installed") && done.contains("Claude Code: installed"), "{done}");
    assert_eq!(names(&place.path("film")), [".agents", ".claude"]);
    for folder in PLACES {
        assert!(!place.path(folder).exists(), "the account's own folders are left alone");
    }
    place.eon(&["skills", "install", "--project", "nowhere"]).bad("is not a folder");
}

fn sha256_of(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}
