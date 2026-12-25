//! What makes a frame look cheap or hard to read: small, cut, faint or crossing text, and an empty stage.
use crate::picture::Picture;
use serde_json::Value;
use std::collections::HashMap;

struct Run {
    text: String,
    size: f64,
    opacity: f64,
    colour: Option<([f64; 3], f64)>,
    boxes: Vec<[f64; 4]>,
}

fn colour(text: &str) -> Option<([f64; 3], f64)> {
    let n: Vec<f64> = text.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|p| p.parse().ok()).collect();
    (n.len() >= 3 && text.starts_with("rgb")).then(|| ([n[0] / 255.0, n[1] / 255.0, n[2] / 255.0], n.get(3).copied().unwrap_or(1.0)))
}
fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let light = |c: [f64; 3]| c.iter().zip([0.2126, 0.7152, 0.0722]).map(|(v, k)| k * if *v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }).sum::<f64>();
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// How much of the stage holds something, and its emptiest half.
fn used(p: &Picture) -> (f64, &'static str, f64) {
    let mut colours: HashMap<[u8; 3], usize> = HashMap::new();
    let coarse = |q: &[u8; 4]| [q[0] / 16, q[1] / 16, q[2] / 16];
    p.points.iter().step_by(7).for_each(|q| *colours.entry(coarse(q)).or_default() += 1);
    let common = colours.into_iter().max_by_key(|(c, n)| (*n, *c)).map_or([0; 3], |(c, _)| c.map(|v| v as i32 * 16 + 8));
    let step = (p.width / 48).max(1);
    let (across, down) = (p.width * 9 / 10 / step, p.height * 8 / 10 / step);
    let cell = |x: usize, y: usize| {
        let (left, top) = (p.width / 20 + x * step, p.height / 10 + y * step);
        let differ = (0..step).step_by(3).flat_map(|dy| (0..step).step_by(3).map(move |dx| (dx, dy))).map(|(dx, dy)| {
            let q = p.points[(top + dy).min(p.height - 1) * p.width + (left + dx).min(p.width - 1)];
            (0..3).any(|c| (q[c] as i32 - common[c]).abs() > 24) as usize
        });
        let (n, all) = differ.fold((0, 0), |(n, all), d| (n + d, all + 1));
        n as f64 > 0.03 * all as f64
    };
    let part = |xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
        let all = xs.len() * ys.len();
        ys.flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|(x, y)| cell(*x, *y)).count() as f64 / all.max(1) as f64
    };
    let halves = [("left", part(0..across / 2, 0..down)), ("right", part(across / 2..across, 0..down)), ("top", part(0..across, 0..down / 2)), ("bottom", part(0..across, down / 2..down))];
    let emptiest = halves.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or(("left", 1.0));
    (part(0..across, 0..down), emptiest.0, emptiest.1)
}

/// Problems on one frame, from the page's own report of its text and the picture.
pub fn problems(report: &Value, picture: &Picture) -> Vec<String> {
    let (w, h) = (picture.width as f64, picture.height as f64);
    let small = 28.0 / 1080.0 * h.min(w);
    let mut found = vec![];
    let mut runs = vec![];
    for r in report["runs"].as_array().into_iter().flatten() {
        let boxes: Vec<[f64; 4]> = r["lines"].as_array().into_iter().flatten().map(|l| std::array::from_fn(|i| l[i].as_f64().unwrap_or(0.0))).collect();
        let run = Run { text: r["text"].as_str().unwrap_or_default().chars().take(40).collect(), size: r["size"].as_f64().unwrap_or(0.0), opacity: r["opacity"].as_f64().unwrap_or(1.0), colour: r["color"].as_str().and_then(colour), boxes };
        let said = &run.text;
        if run.size < small - 0.1 {
            found.push(format!("text of {:.0} px is under {small:.0} px: \"{said}\"", run.size));
        }
        r["broken"].as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|b| found.push(format!("a word is broken over two lines: \"{b}\"")));
        if r["clipped"] == true {
            found.push(format!("its box cuts the text \"{said}\""));
        }
        if run.boxes.iter().any(|[l, t, bw, bh]| *l < -1.0 || *t < -1.0 || l + bw > w + 1.0 || t + bh > h + 1.0) {
            found.push(format!("text runs off the frame: \"{said}\""));
        } else if run.opacity >= 0.3 && run.boxes.iter().any(|[_, t, _, bh]| t + bh > 0.9 * h + 1.0) {
            found.push(format!("text in the lowest tenth, where captions go: \"{said}\""));
        }
        let inside = run.boxes.iter().find(|[l, t, bw, bh]| *bw >= 4.0 && *bh >= 4.0 && *l >= 0.0 && *t >= 0.0 && l + bw <= w && t + bh <= h);
        if let (Some((ink, solid)), Some([l, t, bw, bh]), true) = (run.colour, inside, run.opacity >= 0.3) {
            // The middle value of the box is what lies behind its letters.
            let mut behind = [0.0; 3];
            for (c, b) in behind.iter_mut().enumerate() {
                let mut all: Vec<u8> = (*t as usize..(t + bh) as usize).step_by(2).flat_map(|y| (*l as usize..(l + bw) as usize).step_by(2).map(move |x| (x, y))).map(|(x, y)| picture.points[y * picture.width + x][c]).collect();
                let middle = all.len() / 2;
                *b = *all.select_nth_unstable(middle).1 as f64 / 255.0;
            }
            let shown = std::array::from_fn(|c| behind[c] + (ink[c] - behind[c]) * run.opacity * solid);
            let ratio = contrast(shown, behind);
            if ratio < 3.0 {
                found.push(format!("text is hard to see against what is behind it ({ratio:.1} to 1): \"{said}\""));
            }
        }
        runs.push(run);
    }
    let over = |a: &[f64; 4], b: &[f64; 4]| {
        let side = |i: usize| ((a[i] + a[i + 2]).min(b[i] + b[i + 2]) - a[i].max(b[i])).max(0.0);
        side(0) * side(1) > 0.25 * (a[2] * a[3]).min(b[2] * b[3])
    };
    for (i, a) in runs.iter().enumerate() {
        for b in &runs[i + 1..] {
            if a.opacity >= 0.3 && b.opacity >= 0.3 && a.boxes.iter().any(|x| b.boxes.iter().any(|y| over(x, y))) {
                found.push(format!("two texts overlap: \"{}\" and \"{}\"", a.text, b.text));
            }
        }
    }
    let faint = runs.iter().filter(|r| r.opacity < 0.6).count();
    if runs.len() >= 3 && faint * 2 > runs.len() {
        found.push("most of the text is faded".into());
    }
    let (share, half, least) = used(picture);
    if share < 0.3 {
        found.push(format!("only {:.0}% of the stage has anything in it", share * 100.0));
    } else if least < 0.08 {
        found.push(format!("the {half} half of the stage is empty"));
    }
    report["fonts"].as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|f| found.push(format!("this computer has none of these fonts: {f}. Add one that it has")));
    let mut seen = std::collections::HashSet::new();
    found.retain(|f| seen.insert(f.clone()));
    found
}

#[cfg(test)]
#[test]
fn faults_of_a_frame_are_named() {
    let mut p = Picture::new(1920, 1080, [20, 20, 40, 255]);
    let text = |t: &str, size: f64, colour: &str, at: [f64; 4]| serde_json::json!({ "text": t, "size": size, "opacity": 1, "color": colour, "lines": [at], "broken": [], "clipped": false });
    let report = serde_json::json!({ "runs": [text("tiny", 20.0, "rgb(255, 255, 255)", [100.0, 100.0, 200.0, 30.0]), text("faint", 60.0, "rgb(40, 40, 60)", [100.0, 300.0, 300.0, 60.0]), text("low", 60.0, "rgb(255, 255, 255)", [100.0, 1000.0, 300.0, 60.0])], "fonts": ["Nope"] });
    let found = problems(&report, &p).join("\n");
    for part in ["under 28 px: \"tiny\"", "hard to see against what is behind it (1.3 to 1): \"faint\"", "lowest tenth, where captions go: \"low\"", "only 0% of the stage", "none of these fonts: Nope"] {
        assert!(found.contains(part), "{part} is not in {found}");
    }
    p.fill((0, 0, 1000, 1080), [200, 200, 0, 255]);
    assert!(problems(&serde_json::json!({}), &p).join("").contains("half of the stage is empty"));
}
