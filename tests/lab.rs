//! `eon lab`: the starter, the page to play it on, and the check. What needs a browser is skipped without one, except in CI.
mod common;
use common::*;

#[test]
fn the_starter_passes_and_a_dull_page_does_not() {
    let place = Place::new("lab-check");
    place.eon(&["lab", "new", "spark"]).good();
    place.eon(&["lab", "new", "spark"]).bad("already has an index.html");
    place.write("dull/index.html", format!(r#"<!doctype html><meta charset="utf-8"><title>Dull</title><script src="gone.js"></script><p>{}</p>
<button style="width:20px;height:20px"></button><p style="font-size:9px">tiny words</p><script>console.error('oh no')</script>"#, "word ".repeat(60)));
    if !has_ffmpeg() {
        return;
    }
    let dull = place.eon(&["lab", "check", "dull", "--out", "dull-out", "--wait", "0.2"]);
    if !dull.ok && dull.err.contains("EON_BROWSER") {
        assert!(std::env::var_os("CI").is_none());
        return eprintln!("skipped: no browser");
    }
    for fault in ["gone.js is missing", "oh no", "words before the first touch", "a touch in the middle changes almost nothing", "a control without a name", "text under 12 px", "smaller than a finger"] {
        assert!(!dull.ok && dull.err.contains(fault), "{fault}: {}", dull.err);
    }
    let said = place.eon(&["lab", "check", "spark", "--out", "out"]).good();
    assert!(said.contains("nothing is broken") && place.path("out/sheet.jpg").is_file() && place.path("out/phone-3-solved.png").is_file(), "{said}");
}

#[test]
fn a_lab_opens_on_one_page_that_changes_folders() {
    let place = Place::new("lab-open");
    let pages = Pages(&place);
    place.eon(&["lab", "new", "one"]).good();
    place.write("two/index.html", "<p>second");
    place.write("secret.txt", "private");
    place.eon(&["lab", "open", "one", "--no-open"]).good();
    let running = pages.running();
    assert_eq!(running.len(), 1, "{running:?}");
    let url = &running[0];
    assert!(String::from_utf8_lossy(&ask(url, "/", &[], None).2).contains("One spark"));
    assert_eq!(ask(url, "/%2e%2e/secret.txt", &[], None).0, 404);
    place.eon(&["lab", "open", "two", "--no-open"]).good();
    assert_eq!(pages.running(), running, "the same page is used again");
    assert!(String::from_utf8_lossy(&ask(url, "/", &[], None).2).contains("second"));
    place.eon(&["lab", "open", "nowhere", "--no-open"]).bad("nowhere");
}
