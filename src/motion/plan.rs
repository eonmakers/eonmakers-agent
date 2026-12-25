//! What a motion video is: its scenes, words, sounds and pictures. Everything is checked before any work.
use crate::Result;
use crate::film::schema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub static SCHEMA: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("plan.schema.json")).expect("the plan schema is valid"));
/// The longest video, and the longest song that one can follow.
pub const LONGEST: f64 = 900.0;
pub const SONG: f64 = 180.0;

#[derive(Deserialize)]
pub struct Speaker {
    pub id: String,
    pub name: Option<String>,
    pub voice: Option<String>,
    pub voice_text: Option<String>,
}
#[derive(Deserialize)]
pub struct Line {
    pub id: String,
    pub speaker: String,
    pub text: String,
    /// How to say it, when that is not how it is written.
    pub spoken: Option<String>,
    pub pause: Option<f64>,
    pub recording: Option<String>,
    pub seed: Option<i64>,
}
#[derive(Deserialize)]
pub struct Cue {
    pub sound: Option<String>,
    pub file: Option<String>,
    pub line: Option<String>,
    pub phrase: Option<String>,
    pub at: Option<f64>,
    #[serde(default)]
    pub offset: f64,
    #[serde(default)]
    pub gain_db: f64,
}
#[derive(Deserialize)]
pub struct Clip {
    pub file: String,
    #[serde(default)]
    pub start: f64,
    #[serde(default)]
    pub r#in: f64,
    pub duration: f64,
    #[serde(default = "one")]
    pub rate: f64,
    /// Whether its own sound is heard: "under" the voice, or as a "voice".
    pub sound: Option<String>,
    /// What people say in it, for the captions.
    #[serde(default)]
    pub said: Vec<Said>,
}
#[derive(Deserialize)]
pub struct Said {
    pub text: String,
    pub start: f64,
    pub end: f64,
}
fn one() -> f64 {
    1.0
}
#[derive(Deserialize)]
pub struct Scene {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub lines: Vec<Line>,
    #[serde(default)]
    pub sfx: Vec<Cue>,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub clips: Vec<Clip>,
    #[serde(default)]
    pub lyrics: Vec<String>,
    pub weight: Option<f64>,
    pub lead_in: Option<f64>,
    pub tail: Option<f64>,
    pub seconds: Option<f64>,
    pub template: Option<String>,
    #[serde(default)]
    pub visual: Value,
    #[serde(default)]
    pub annotations: Vec<Value>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Music {
    pub style: Option<String>,
    pub mood: Option<String>,
    pub tempo: Option<f64>,
    pub key: Option<String>,
    pub seed: u64,
    pub file: Option<String>,
    pub start: f64,
    pub duck: Option<bool>,
    pub gain_db: f64,
    pub parts: Vec<Stretch>,
}
/// Music, or the sound of a place, from one scene to another.
#[derive(Deserialize)]
pub struct Stretch {
    pub from: String,
    pub to: String,
    #[serde(default, rename = "loop")]
    pub repeat: bool,
    #[serde(flatten)]
    pub music: Music,
}
#[derive(Deserialize)]
pub struct Song {
    pub file: Option<String>,
    pub caption: Option<String>,
    pub lyrics: Option<String>,
    pub seconds: Option<f64>,
    pub seed: Option<i64>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Effects {
    pub mode: Option<String>,
    pub gain_db: f64,
}
#[derive(Deserialize)]
pub struct Asset {
    pub id: String,
    pub kind: String,
    pub file: String,
    pub duration: Option<f64>,
    #[serde(default)]
    pub r#in: f64,
}
#[derive(Deserialize)]
pub struct Plan {
    pub title: String,
    pub language: String,
    #[serde(default = "wide")]
    pub width: u32,
    #[serde(default = "high")]
    pub height: u32,
    #[serde(default = "rate")]
    pub fps: u32,
    #[serde(default)]
    pub speakers: Vec<Speaker>,
    #[serde(default)]
    pub seed: i64,
    #[serde(default)]
    pub music: Music,
    pub song: Option<Song>,
    #[serde(default)]
    pub sfx: Effects,
    #[serde(default)]
    pub ambience: Vec<Stretch>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    pub scenes: Vec<Scene>,
    /// As it is written, for the page.
    #[serde(skip)]
    pub raw: Value,
    #[serde(skip)]
    pub folder: PathBuf,
}
fn wide() -> u32 {
    1920
}
fn high() -> u32 {
    1080
}
fn rate() -> u32 {
    24
}

impl Plan {
    pub fn read(path: &Path) -> Result<Plan> {
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let raw: Value = serde_json::from_slice(&bytes).map_err(|e| format!("{} is not valid JSON: {e}", path.display()))?;
        let mut problems = schema::problems(&SCHEMA, &raw);
        if problems.is_empty() {
            let mut plan: Plan = serde_json::from_value(raw.clone()).map_err(|e| format!("{}: {e}", path.display()))?;
            problems = plan.problems();
            if problems.is_empty() {
                plan.raw = raw;
                plan.raw["format"] = plan.format().into();
                plan.folder = path.parent().map(Into::into).unwrap_or_default();
                return Ok(plan);
            }
        }
        Err(format!("{} has {} to fix:\n{}", path.display(), crate::film::plan::count(problems.len(), "problem"), problems.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")))
    }

    pub fn format(&self) -> &'static str {
        if self.song.is_some() { "song" } else if self.speakers.len() > 1 { "duo" } else { "solo" }
    }
    /// Drawn on a whiteboard by this program, not by a page of its own.
    pub fn board(&self) -> bool {
        self.scenes.iter().any(|s| s.template.is_some())
    }
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.scenes.iter().flat_map(|s| &s.lines)
    }
    pub fn file(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }
    /// The work files: the voice, the times, the whole sound.
    pub fn made(&self, name: &str) -> PathBuf {
        self.folder.join("made").join(name)
    }
    /// How long it should last, from its number of words.
    pub fn estimate(&self) -> f64 {
        if let Some(song) = &self.song {
            return song.seconds.unwrap_or(0.0);
        }
        self.scenes.iter().map(|s| {
            let spoken: f64 = s.lines.iter().enumerate().map(|(i, l)| {
                let (words, letters) = (l.text.split_whitespace().count(), l.text.chars().filter(|c| *c > '\u{2e80}').count());
                l.pause.unwrap_or(if i > 0 { 0.35 } else { 0.0 }) + (words as f64 / 2.5).max(letters as f64 / 4.5).max(0.6)
            }).sum();
            (s.lead_in.unwrap_or(0.6) + spoken + s.tail.unwrap_or(0.8)).max(s.seconds.unwrap_or(0.0))
        }).sum()
    }

    fn problems(&self) -> Vec<String> {
        let mut found = vec![];
        let mut wrong = |what: String| found.push(what);
        let twice = |ids: Vec<&String>| { let mut seen = HashSet::new(); ids.into_iter().find(|i| !seen.insert(*i)).cloned() };
        for (what, ids) in [("scene", self.scenes.iter().map(|s| &s.id).collect()), ("line", self.lines().map(|l| &l.id).collect()), ("speaker", self.speakers.iter().map(|s| &s.id).collect()), ("asset", self.assets.iter().map(|a| &a.id).collect::<Vec<_>>())] {
            if let Some(id) = twice(ids) {
                wrong(format!("two of them are called {what} {id}"));
            }
        }
        if let Some(song) = &self.song {
            if song.file.is_none() && (song.caption.is_none() || song.lyrics.is_none() || song.seconds.is_none()) {
                wrong("song: give a file, or caption, lyrics and seconds to make one".into());
            }
            if !self.speakers.is_empty() || self.lines().next().is_some() || self.raw_music() {
                wrong("a video to a song has no speakers, lines or music of its own".into());
            }
        } else {
            if self.lines().next().is_none() && self.scenes.iter().any(|s| s.seconds.is_none()) {
                wrong("give the scenes lines to speak, or seconds".into());
            }
            for s in &self.scenes {
                if s.lines.is_empty() && s.seconds.is_none() {
                    wrong(format!("scene {}: nobody speaks, so give it seconds", s.id));
                }
                if !s.lyrics.is_empty() || s.weight.is_some() {
                    wrong(format!("scene {}: lyrics and weight are for a video to a song", s.id));
                }
            }
            for l in self.lines() {
                match self.speakers.iter().find(|s| s.id == l.speaker) {
                    None => wrong(format!("line {}: there is no speaker {}", l.id, l.speaker)),
                    Some(s) if s.voice.is_none() && l.recording.is_none() => wrong(format!("line {}: give speaker {} a voice, or the line a recording", l.id, s.id)),
                    _ => {}
                }
            }
            for s in self.speakers.iter().filter(|s| !self.lines().any(|l| l.speaker == s.id)) {
                wrong(format!("speaker {} says nothing", s.id));
            }
            if let [a, b] = &self.speakers[..] && a.voice.is_some() && a.voice == b.voice {
                wrong("the two speakers need different voices".into());
            }
        }
        if self.raw_music() && !self.music.parts.is_empty() {
            wrong("music: give parts, or one piece for the whole video".into());
        }
        let place = |id: &str| self.scenes.iter().position(|s| s.id == id);
        for (what, s) in self.music.parts.iter().map(|p| ("music", p)).chain(self.ambience.iter().map(|p| ("ambience", p))) {
            match (place(&s.from), place(&s.to)) {
                (Some(a), Some(b)) if a <= b => {}
                _ => wrong(format!("{what} from {} to {}: name two scenes, in order", s.from, s.to)),
            }
        }
        for (s, c) in self.scenes.iter().flat_map(|s| s.clips.iter().map(move |c| (s, c))) {
            if c.sound.is_some() && c.rate != 1.0 {
                wrong(format!("scene {}: {} can be heard only at its own speed. Leave out rate", s.id, c.file));
            }
            if c.sound.as_deref() != Some("voice") && !c.said.is_empty() {
                wrong(format!("scene {}: {} has said, so give it \"sound\": \"voice\"", s.id, c.file));
            }
        }
        let silent = self.sfx.mode.as_deref() == Some("none");
        for s in &self.scenes {
            for (i, cue) in s.sfx.iter().enumerate() {
                let at = format!("scene {}, sound {}", s.id, i + 1);
                if cue.sound.is_some() == cue.file.is_some() {
                    wrong(format!("{at}: name a sound or a file"));
                }
                if cue.line.is_some() && cue.at.is_some() {
                    wrong(format!("{at}: place it by a line or by at, not both"));
                }
                match (&cue.line, &cue.phrase) {
                    (None, Some(_)) => wrong(format!("{at}: a phrase needs its line")),
                    (Some(line), phrase) => match self.said(s).into_iter().find(|(id, _)| id == line) {
                        None => wrong(format!("{at}: line {line} is not in this scene")),
                        Some((_, text)) if phrase.as_ref().is_some_and(|p| !text.contains(p)) => wrong(format!("{at}: line {line} does not say \"{}\"", phrase.as_deref().unwrap_or_default())),
                        _ => {}
                    },
                    _ => {}
                }
            }
            if silent && !s.sfx.is_empty() {
                wrong(format!("scene {}: sfx.mode is none, so it cannot have sounds", s.id));
            }
        }
        if self.board() {
            super::board::problems(self, &mut found);
        } else if !self.assets.is_empty() || self.scenes.iter().any(|s| !s.annotations.is_empty() || !s.visual.is_null()) {
            found.push("assets, visual and annotations are for whiteboard scenes, which have a template".into());
        }
        found
    }
    fn raw_music(&self) -> bool {
        self.music.file.is_some() || self.music.style.is_some()
    }
    /// The lines of a scene, or of a song, with their names.
    pub fn said<'a>(&self, scene: &'a Scene) -> Vec<(String, &'a str)> {
        if self.song.is_some() {
            return scene.lyrics.iter().enumerate().map(|(i, l)| (format!("{}-lyric-{i}", scene.id), l.as_str())).collect();
        }
        scene.lines.iter().map(|l| (l.id.clone(), l.text.as_str())).collect()
    }

    /// Files the plan names that are not there.
    pub fn missing(&self) -> Vec<String> {
        let voices = self.speakers.iter().filter(|s| self.lines().any(|l| l.speaker == s.id && l.recording.is_none())).filter_map(|s| s.voice.as_ref());
        let named = voices.chain(self.lines().filter_map(|l| l.recording.as_ref())).chain(&self.music.file).chain(self.music.parts.iter().chain(&self.ambience).filter_map(|p| p.music.file.as_ref())).chain(self.song.iter().filter_map(|s| s.file.as_ref())).chain(self.assets.iter().map(|a| &a.file))
            .chain(self.scenes.iter().flat_map(|s| s.sfx.iter().filter_map(|c| c.file.as_ref()).chain(&s.images).chain(s.clips.iter().map(|c| &c.file))));
        let mut all: Vec<String> = named.filter(|n| !self.file(n).is_file()).cloned().collect();
        all.sort();
        all.dedup();
        all
    }
}

/// When everything is said and shown. It follows the recorded voice, or the song.
#[derive(Deserialize, serde::Serialize)]
pub struct Timeline {
    pub fps: u32,
    pub seconds: f64,
    pub frames: usize,
    pub scenes: Vec<Timed>,
    /// What it was made from.
    pub plan: String,
}
#[derive(Deserialize, serde::Serialize)]
pub struct Timed {
    pub id: String,
    pub title: String,
    pub start: f64,
    pub end: f64,
    pub lines: Vec<Spoken>,
}
#[derive(Clone, Deserialize, serde::Serialize)]
pub struct Spoken {
    pub id: String,
    pub speaker: String,
    pub text: String,
    pub start: f64,
    pub end: f64,
    /// When each letter is said, from the line's start, if a recogniser has listened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<Vec<f64>>,
}

impl Plan {
    /// The parts of the plan that are heard, as one short name. The picture can change without a new sound.
    pub fn heard(&self) -> String {
        let scenes: Vec<_> = self.raw["scenes"].as_array().into_iter().flatten().map(|s| json!([s["id"], s["title"], s["lines"], s["sfx"], s["lyrics"], s["weight"], s["lead_in"], s["tail"], s["seconds"], s["clips"].as_array().into_iter().flatten().filter(|c| !c["sound"].is_null()).collect::<Vec<_>>()])).collect();
        let r = &self.raw;
        crate::job::sha256(json!([scenes, r["speakers"], r["music"], r["song"], r["sfx"], r["ambience"], r["seed"], r["language"], r["fps"]]).to_string().as_bytes())[..12].into()
    }
    pub fn timeline(&self) -> Result<Timeline> {
        let path = self.made("timeline.json");
        let old: Option<Timeline> = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
        match old {
            Some(t) if t.plan == self.heard() && self.made("sound.wav").is_file() => Ok(t),
            Some(_) => Err("the plan's words or sounds have changed. Run eon motion sound again".into()),
            None => Err("the sound decides the timing. Run eon motion sound first".into()),
        }
    }
    /// Scenes one after another. `length` gives how long each recorded line lasts.
    pub fn placed(&self, length: impl Fn(&Line) -> f64) -> Result<Timeline> {
        let rate = self.fps as f64;
        let neat = |s: f64| (s * 1000.0).round() / 1000.0;
        let (mut at, mut scenes) = (0.0, vec![]);
        for s in &self.scenes {
            let start: f64 = at;
            at += s.lead_in.unwrap_or(0.6);
            let mut lines = vec![];
            for (i, l) in s.lines.iter().enumerate() {
                at += l.pause.unwrap_or(if i > 0 { 0.35 } else { 0.0 });
                let end = at + length(l);
                lines.push(Spoken { id: l.id.clone(), speaker: l.speaker.clone(), text: l.text.clone(), start: neat(at), end: neat(end), heard: None });
                at = end;
            }
            at = (at + s.tail.unwrap_or(0.8)).max(start + s.seconds.unwrap_or(0.0));
            // Scenes change on a whole frame, so that picture and sound stay together.
            at = (at * rate).round() / rate;
            scenes.push(Timed { id: s.id.clone(), title: s.title.clone(), start: neat(start), end: neat(at), lines });
        }
        self.whole(at, scenes)
    }
    /// Scenes that share a song by weight, with their lyrics spread inside each.
    pub fn sung(&self, seconds: f64) -> Result<Timeline> {
        let rate = self.fps as f64;
        let grid = |s: f64| (s * rate).round() / rate;
        let neat = |s: f64| (s * 1000.0).round() / 1000.0;
        let seconds = (seconds * rate).floor() / rate;
        let total: f64 = self.scenes.iter().map(|s| s.weight.unwrap_or(1.0)).sum();
        let (mut at, mut scenes) = (0.0, vec![]);
        for (i, s) in self.scenes.iter().enumerate() {
            let end = if i + 1 == self.scenes.len() { seconds } else { grid(at + seconds * s.weight.unwrap_or(1.0) / total) };
            let step = (end - at) / s.lyrics.len().max(1) as f64;
            let lines = self.said(s).into_iter().enumerate().map(|(n, (id, text))| Spoken { id, speaker: "song".into(), text: text.into(), start: neat(at + n as f64 * step), end: neat(at + (n + 1) as f64 * step), heard: None }).collect();
            scenes.push(Timed { id: s.id.clone(), title: s.title.clone(), start: neat(at), end: neat(end), lines });
            at = end;
        }
        self.whole(at, scenes)
    }
    fn whole(&self, seconds: f64, scenes: Vec<Timed>) -> Result<Timeline> {
        if seconds > LONGEST {
            return Err(format!("it would last {seconds:.0} s, and the most is {LONGEST:.0} s. Shorten the words, or make two parts"));
        }
        let timeline = Timeline { fps: self.fps, seconds, frames: (seconds * self.fps as f64).round() as usize, scenes, plan: self.heard() };
        for (s, t) in self.scenes.iter().zip(&timeline.scenes) {
            if let Some(c) = s.clips.iter().find(|c| c.start + c.duration > t.end - t.start + 0.001) {
                return Err(format!("scene {} lasts {:.2} s, so {} is still playing at its end. Change its start or duration, or give the scene more seconds", s.id, t.end - t.start, c.file));
            }
        }
        Ok(timeline)
    }
}

impl Spoken {
    /// When some of its words begin. Without a recogniser, by their place among the letters.
    pub fn phrase(&self, words: Option<&str>) -> Option<f64> {
        let place = self.text[..self.text.find(words.unwrap_or_default())?].chars().count();
        Some(self.start + match &self.heard {
            Some(times) => times[place],
            None => place as f64 / self.text.chars().count() as f64 * (self.end - self.start),
        })
    }
}
impl Timeline {
    /// When a cue is heard.
    pub fn when(&self, scene: usize, cue: &Cue) -> f64 {
        let s = &self.scenes[scene];
        let at = match cue.line.as_ref().and_then(|id| s.lines.iter().find(|l| l.id == *id)) {
            Some(l) => l.phrase(cue.phrase.as_deref()).unwrap_or(l.start),
            None => s.start + cue.at.unwrap_or(0.0) * (s.end - s.start),
        };
        at + cue.offset
    }
}
