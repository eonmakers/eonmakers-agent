//! A film plan: places, people, clips, and the shots, lines and sounds in them. Times are in frames, 24 a second.
//! A clip is made in one request and holds one or more shots.
use super::{prompt, schema};
use crate::{Result, job};
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::path::Path;
use std::sync::LazyLock;

pub const FPS: f64 = 24.0;
const LONGEST_FILM: i64 = 4320;
const SHORTEST_SHOT: i64 = 24;

macro_rules! names {
    ($($(#[$note:meta])* $name:ident { $($(#[$rename:meta])* $value:ident),* $(,)? })*) => { $(
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        $(#[$note])*
        pub enum $name { $($(#[$rename])* $value),* }
    )* };
}
names! {
    AssetKind { Image, Audio }
    AudioMode { #[serde(alias = "qwen_tts")] Lines, SourceTrack, Native }
    Output { Native, Sync }
    Role { Dialogue, Music, Soundtrack }
    Gate { Enforce, Report }
    CueKind { Music, Ambience, Effect }
    Placement { Post, Reference }
    Over { Excerpt, File }
    DuckStyle { Hold, Breathe }
    Orientation { Landscape, Portrait }
    Profile { Draft, Prod }
    ShotKind { Speaker, Reaction, TwoShot, Establishing, Insert }
    Size { ExtremeWide, Wide, Full, Medium, MediumClose, CloseUp, ExtremeCloseUp, Insert }
    Angle { EyeLevel, Low, High, Overhead, Dutch, OverShoulder, Pov }
    Movement { Locked, Pan, Tilt, PushIn, PullOut, Dolly, Tracking, Handheld, Crane }
    MadeBy { Video, VideoCode, Code }
    Pacing { Transition, Narrative, Payoff }
    Performance { Speech, Singing }
    RepairKind { Mute, Soften }
    /// `Direct` draws small letters correctly and takes about twice as long.
    Sampling { Direct, Upscale }
}

/// Fields that are left out stay out when a plan is written.
macro_rules! records {
    ($($name:ident { $($(#[$extra:meta])* $field:ident: $kind:ty),* $(,)? })*) => { $(
        #[derive(Clone, Debug, Serialize, Deserialize)]
        pub struct $name { $($(#[$extra])* pub $field: $kind),* }
    )* };
}
records! {
    Plan {
        project_id: String,
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")] chapter: Option<Chapter>,
        #[serde(skip_serializing_if = "Option::is_none")] style: Option<String>,
        assets: Vec<Asset>,
        #[serde(default)] characters: Vec<Character>,
        #[serde(default)] props: Vec<Prop>,
        scenes: Vec<Scene>,
        audio: Audio,
        #[serde(skip_serializing_if = "Option::is_none")] music: Option<Music>,
        #[serde(default)] sound_cues: Vec<Cue>,
        #[serde(default)] mix: Mix,
        #[serde(default)] render: Render,
        #[serde(default)] execution: Execution,
        clips: Vec<Clip>,
    }
    Chapter {
        series_id: String,
        index: u32,
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")] synopsis: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] continuity_in: Option<String>,
    }
    Asset {
        id: String,
        #[serde(rename = "type")] kind: AssetKind,
        filename: String,
        #[serde(skip_serializing_if = "Option::is_none")] sha256: Option<String>,
    }
    Character {
        id: String,
        name: String,
        description: String,
        image_asset_ids: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")] voice_asset_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] voice_text: Option<String>,
    }
    Prop { id: String, name: String, description: String, image_asset_ids: Vec<String> }
    Scene { id: String, description: String, image_asset_ids: Vec<String>, camera_axis: String, continuity: String }
    Audio {
        mode: AudioMode,
        #[serde(skip_serializing_if = "Option::is_none")] language: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] seed: Option<i64>,
        #[serde(default)] pronunciations: BTreeMap<String, String>,
        #[serde(skip_serializing_if = "Option::is_none")] gate: Option<Gate>,
        #[serde(skip_serializing_if = "Option::is_none")] condition_voices: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] asset_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] conditioning_asset_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] output_mode: Option<Output>,
        #[serde(skip_serializing_if = "Option::is_none")] reference_role: Option<Role>,
    }
    Music {
        caption: String,
        lyrics: String,
        #[serde(skip_serializing_if = "Option::is_none")] seed: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")] gain_db: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] duck_db: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] fade_in_frames: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")] fade_out_frames: Option<i64>,
        #[serde(default)] allow_short: bool,
        #[serde(skip_serializing_if = "Option::is_none")] placement: Option<Placement>,
        #[serde(skip_serializing_if = "Option::is_none")] start_frame: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")] end_frame: Option<i64>,
    }
    Cue {
        id: String,
        kind: CueKind,
        /// Set when the recording was made with the sound model.
        #[serde(skip_serializing_if = "Option::is_none")] provider: Option<String>,
        asset_id: String,
        description: String,
        #[serde(skip_serializing_if = "Option::is_none")] caption: Option<String>,
        clip_id: String,
        start_frame: f64,
        #[serde(skip_serializing_if = "Option::is_none")] frames: Option<f64>,
        #[serde(default)] source_start_seconds: f64,
        #[serde(skip_serializing_if = "Option::is_none")] source_end_seconds: Option<f64>,
        #[serde(default, rename = "loop")] repeat: bool,
        #[serde(default)] gain_db: f64,
        #[serde(skip_serializing_if = "Option::is_none")] level_db: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] level_over: Option<Over>,
        #[serde(skip_serializing_if = "Option::is_none")] level_group: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] lift: Option<Lift>,
        #[serde(default)] fade_in_frames: f64,
        #[serde(default)] fade_out_frames: f64,
        #[serde(skip_serializing_if = "Option::is_none")] duck_db: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] placement: Option<Placement>,
    }
    Clip {
        id: String,
        scene_id: String,
        frames: i64,
        #[serde(default)] reference_asset_ids: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")] first_frame_asset_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] last_frame_asset_id: Option<String>,
        summary: String,
        shots: Vec<Shot>,
        #[serde(default)] dialogue: Vec<Line>,
        #[serde(default)] continuity_in: String,
        #[serde(default)] continuity_out: String,
        #[serde(skip_serializing_if = "Option::is_none")] seed: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")] beat: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] pacing: Option<Pacing>,
        #[serde(default)] atmosphere: String,
        #[serde(default)] sound: String,
        #[serde(default)] quiet: String,
        #[serde(default)] audio_repairs: Vec<Repair>,
        #[serde(skip_serializing_if = "Option::is_none")] text_sampling: Option<Sampling>,
        /// A video to use for the clip, instead of making one.
        #[serde(skip_serializing_if = "Option::is_none")] video: Option<String>,
    }
    Shot {
        id: String,
        /// Left out, the shot starts where the one before it ends.
        #[serde(default = "unset")] start_frame: i64,
        end_frame: i64,
        kind: ShotKind,
        #[serde(skip_serializing_if = "Option::is_none")] focus_character_id: Option<String>,
        #[serde(default)] visible_character_ids: Vec<String>,
        #[serde(default)] offscreen_speaker_ids: Vec<String>,
        camera: String,
        action: String,
        #[serde(default)] listener_actions: Vec<Listener>,
        #[serde(skip_serializing_if = "Option::is_none")] size: Option<Size>,
        #[serde(skip_serializing_if = "Option::is_none")] angle: Option<Angle>,
        #[serde(skip_serializing_if = "Option::is_none")] movement: Option<Movement>,
        #[serde(default)] prop_ids: Vec<String>,
        #[serde(default)] reference_asset_ids: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")] made_by: Option<MadeBy>,
        #[serde(skip_serializing_if = "Option::is_none")] code_note: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] close_view: Option<String>,
        #[serde(default)] sound: String,
    }
    Listener { character_id: String, action: String }
    Line {
        id: String,
        character_id: String,
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")] spoken_text: Option<String>,
        start_frame: i64,
        end_frame: i64,
        delivery: String,
        #[serde(skip_serializing_if = "Option::is_none")] timing: Option<Timing>,
        #[serde(skip_serializing_if = "Option::is_none")] performance: Option<Performance>,
        #[serde(skip_serializing_if = "Option::is_none")] seed: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")] recording: Option<Recording>,
    }
    Timing { spoken_words: f64, words_per_second: f64, pause_seconds: f64, buffer_seconds: f64 }
    Recording {
        asset_id: String,
        #[serde(default)] source_start_seconds: f64,
        #[serde(skip_serializing_if = "Option::is_none")] source_end_seconds: Option<f64>,
        #[serde(default)] delay_seconds: f64,
        #[serde(skip_serializing_if = "Option::is_none")] speech_seconds: Option<[f64; 2]>,
        #[serde(default)] gain_db: f64,
        #[serde(skip_serializing_if = "Option::is_none")] level_over: Option<Over>,
    }
    Repair {
        start_frame: i64,
        end_frame: i64,
        action: RepairKind,
        reason: String,
        #[serde(skip_serializing_if = "Option::is_none")] gain_db: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] lowpass_hz: Option<f64>,
    }
    Finish {
        #[serde(skip_serializing_if = "Option::is_none")] highpass_hz: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] level_db: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] soft_clip: Option<f64>,
    }
    Master {
        #[serde(skip_serializing_if = "Option::is_none")] soft_clip: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] loudness_lufs: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] true_peak_db: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] lra: Option<f64>,
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mix {
    pub duck: Duck,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue: Option<Finish>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub master: Option<Master>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Duck { pub style: DuckStyle, pub lead_seconds: f64, pub tail_seconds: f64, pub ramp_seconds: f64 }
impl Default for Duck {
    fn default() -> Self {
        Duck { style: DuckStyle::Hold, lead_seconds: 0.12, tail_seconds: 0.15, ramp_seconds: 0.18 }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Lift { pub floor_db: f64, pub max_db: f64 }
impl Default for Lift {
    fn default() -> Self {
        Lift { floor_db: -22.0, max_db: 9.0 }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Render {
    pub orientation: Orientation,
    pub profile: Profile,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_face_share: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face_refine_below_px: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_sampling: Option<Sampling>,
}
impl Default for Render {
    fn default() -> Self {
        Render { orientation: Orientation::Landscape, profile: Profile::Prod, max_face_share: None, face_refine_below_px: None, text_sampling: None }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Execution { #[serde(skip_serializing_if = "Option::is_none")] pub seed: Option<i64> }

fn unset() -> i64 {
    -1
}

impl Render {
    /// Width and height of the finished film.
    pub fn size(&self) -> (u32, u32) {
        let (w, h) = if self.profile == Profile::Prod { (1280, 720) } else { (608, 352) };
        if self.orientation == Orientation::Portrait { (h, w) } else { (w, h) }
    }
}

impl CueKind {
    /// How much quieter this is while someone speaks, unless the plan says.
    pub fn duck(self) -> f64 {
        match self { CueKind::Music => -8.0, CueKind::Ambience => -3.0, CueKind::Effect => 0.0 }
    }
    pub fn name(self) -> &'static str {
        match self { CueKind::Music => "music", CueKind::Ambience => "ambience", CueKind::Effect => "effect" }
    }
}
impl Cue {
    /// Made with the sound model, which makes no speech.
    pub fn made(&self) -> bool {
        self.provider.is_some()
    }
    /// `Post`: the recording is laid over the clips' own sound. `Reference`: the clip's sound follows it.
    pub fn placed(&self) -> Placement {
        self.placement.unwrap_or(if self.kind == CueKind::Music || self.made() { Placement::Post } else { Placement::Reference })
    }
}

fn seed(base: Option<i64>, of: &[&str]) -> i64 {
    let hash = job::sha256(serde_json::json!([base, of]).to_string().as_bytes());
    i64::from_str_radix(&hash[..8], 16).unwrap_or(0) % 2_147_483_648
}

/// Things in order, without repeats.
pub fn distinct<T: Clone + Eq + Hash>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = HashSet::new();
    items.into_iter().filter(|i| seen.insert(i.clone())).collect()
}

impl Clip {
    pub fn cast(&self) -> HashSet<&str> {
        self.shots.iter().flat_map(|s| &s.visible_character_ids).map(String::as_str).collect()
    }
    /// The lines heard at some point between two frames.
    pub fn heard(&self, from: i64, to: i64) -> impl Iterator<Item = &Line> {
        self.dialogue.iter().filter(move |l| l.start_frame < to && l.end_frame > from)
    }
}

impl Plan {
    /// Read a plan, fill in what it leaves out, and check it. The error lists every problem.
    pub fn load(path: &Path) -> Result<Plan> {
        let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| format!("{} is not valid JSON: {e}", path.display()))?;
        let named = |problems: Vec<String>| format!("{} has {} to fix:\n{}", path.display(), count(problems.len(), "problem"), problems.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n"));
        let problems = schema::problems(&schema::FILM, &value);
        if !problems.is_empty() {
            return Err(named(problems));
        }
        let mut plan: Plan = serde_json::from_value(value).map_err(|e| format!("{}: {e}", path.display()))?;
        plan.fill();
        let mut problems = plan.problems();
        if problems.is_empty() {
            let long = plan.clips.iter().filter(|c| prompt::compose(&plan, c).chars().count() > prompt::LONGEST);
            problems.extend(long.map(|c| format!("clip {}: its descriptions are too long for one prompt. Shorten them", c.id)));
        }
        if problems.is_empty() { Ok(plan) } else { Err(named(problems)) }
    }

    fn fill(&mut self) {
        let (characters, props, scenes) = (&self.characters, &self.props, &self.scenes);
        for clip in &mut self.clips {
            let mut cursor = 0;
            for shot in &mut clip.shots {
                if shot.start_frame < 0 {
                    shot.start_frame = cursor;
                }
                cursor = shot.end_frame;
            }
            if clip.reference_asset_ids.is_empty() {
                let cast = clip.cast();
                let used: HashSet<_> = clip.shots.iter().flat_map(|s| &s.prop_ids).collect();
                clip.reference_asset_ids = distinct(characters.iter().filter(|c| cast.contains(c.id.as_str())).flat_map(|c| c.image_asset_ids.clone())
                    .chain(props.iter().filter(|p| used.contains(&p.id)).flat_map(|p| p.image_asset_ids.clone()))
                    .chain(scenes.iter().filter(|s| s.id == clip.scene_id).flat_map(|s| s.image_asset_ids.clone())));
            }
        }
    }

    pub fn frames(&self) -> i64 {
        self.clips.iter().map(|c| c.frames).sum()
    }
    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / FPS
    }
    pub fn character(&self, id: &str) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }
    pub fn prop(&self, id: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.id == id)
    }
    pub fn asset(&self, id: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.id == id)
    }
    pub fn scene(&self, clip: &Clip) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == clip.scene_id)
    }
    pub fn output(&self) -> Output {
        self.audio.output_mode.unwrap_or(Output::Native)
    }
    /// Each clip with its first frame in the film.
    pub fn placed(&self) -> impl Iterator<Item = (i64, &Clip)> {
        self.clips.iter().scan(0, |at, clip| {
            let start = *at;
            *at += clip.frames;
            Some((start, clip))
        })
    }
    /// The film frame a cue starts on.
    pub fn cue_start(&self, cue: &Cue) -> f64 {
        self.placed().find(|(_, c)| c.id == cue.clip_id).map_or(0.0, |(at, _)| at as f64) + cue.start_frame
    }
    /// The cues in the order they are heard.
    pub fn cues(&self) -> Vec<&Cue> {
        let mut cues: Vec<_> = self.sound_cues.iter().collect();
        cues.sort_by(|a, b| self.cue_start(a).total_cmp(&self.cue_start(b)));
        cues
    }
    /// The score is laid over the clips' own sound.
    pub fn score_after(&self) -> bool {
        self.output() == Output::Native && self.music.as_ref().is_some_and(|m| m.placement != Some(Placement::Reference))
    }
    pub fn cue_after(&self, cue: &Cue) -> bool {
        self.output() == Output::Native && cue.placed() == Placement::Post
    }
    /// The clips' sound follows the score.
    pub fn score_followed(&self) -> bool {
        self.music.is_some() && !self.score_after()
    }
    pub fn role(&self) -> Role {
        let mixed = self.score_followed() || self.sound_cues.iter().any(|c| !self.cue_after(c)) || self.audio.mode == AudioMode::SourceTrack;
        self.audio.reference_role.unwrap_or(if mixed { Role::Soundtrack } else { Role::Dialogue })
    }
    /// A line's own seed, the same wherever the line is in the film.
    pub fn line_seed(&self, line: &Line) -> i64 {
        line.seed.unwrap_or_else(|| seed(self.audio.seed, &[&line.id]))
    }
    /// A clip's own seed. New words give a new one, because an old seed tends to repeat its mistakes.
    pub fn clip_seed(&self, clip: &Clip, prompt: &str) -> i64 {
        clip.seed.unwrap_or_else(|| seed(self.execution.seed, &[&clip.id, prompt]))
    }
    /// How long a cue plays, as far as the plan says: from one film frame to another.
    pub fn cue_span(&self, cue: &Cue) -> (f64, f64) {
        let start = self.cue_start(cue);
        let end = match (cue.frames, cue.source_end_seconds) {
            (Some(frames), _) => start + frames,
            (None, Some(end)) => start + (end - cue.source_start_seconds) * FPS,
            _ => self.placed().find(|(_, c)| c.id == cue.clip_id).map_or(start, |(at, c)| (at + c.frames) as f64),
        };
        (start, end)
    }
    /// The clip's first and last frame in the film.
    pub fn span(&self, clip: &Clip) -> (f64, f64) {
        self.placed().find(|(_, c)| c.id == clip.id).map_or((0.0, 0.0), |(at, c)| (at as f64, (at + c.frames) as f64))
    }
    /// What the voice is asked to say, with names spelled as they sound.
    pub fn spoken(&self, line: &Line) -> String {
        let mut text = line.spoken_text.clone().unwrap_or_else(|| line.text.clone());
        for (written, said) in &self.audio.pronunciations {
            if let Ok(word) = Regex::new(&format!(r"(?<!\w){}(?!\w)", fancy_regex::escape(written))) {
                text = word.replace_all(&text, fancy_regex::NoExpand(said)).into_owned();
            }
        }
        text
    }
    /// The pictures to show for a shot: its own, or the cast, props and place in it.
    pub fn shot_pictures(&self, clip: &Clip, shot: &Shot) -> Vec<String> {
        if !shot.reference_asset_ids.is_empty() {
            return shot.reference_asset_ids.clone();
        }
        let cast = shot.visible_character_ids.iter().filter_map(|k| self.character(k)).flat_map(|c| &c.image_asset_ids);
        let props = shot.prop_ids.iter().filter_map(|k| self.prop(k)).flat_map(|p| &p.image_asset_ids);
        let place = self.scene(clip).into_iter().flat_map(|s| &s.image_asset_ids);
        distinct(cast.chain(props).chain(place).cloned()).into_iter().filter(|a| clip.reference_asset_ids.contains(a)).take(9).collect()
    }

    /// Rules that the schema cannot hold.
    fn problems(&self) -> Vec<String> {
        let mut found = vec![];
        let mut wrong = |what: String| found.push(what);
        for (kind, ids) in [
            ("asset", self.assets.iter().map(|x| &x.id).collect::<Vec<_>>()),
            ("character", self.characters.iter().map(|x| &x.id).collect()),
            ("prop", self.props.iter().map(|x| &x.id).collect()),
            ("scene", self.scenes.iter().map(|x| &x.id).collect()),
            ("clip", self.clips.iter().map(|x| &x.id).collect()),
            ("shot", self.clips.iter().flat_map(|c| &c.shots).map(|x| &x.id).collect()),
            ("line", self.clips.iter().flat_map(|c| &c.dialogue).map(|x| &x.id).collect()),
            ("sound cue", self.sound_cues.iter().map(|x| &x.id).collect()),
        ] {
            let mut seen = HashSet::new();
            for id in ids.into_iter().filter(|id| !seen.insert(*id)) {
                wrong(format!("{kind} {id}: this id is used twice"));
            }
        }
        let mut files = HashSet::new();
        for a in &self.assets {
            let name = &a.filename;
            if !inside(name) {
                wrong(format!("asset {}: filename must be a path inside the plan's folder", a.id));
            }
            if !files.insert(name) {
                wrong(format!("asset {}: another asset has the same file", a.id));
            }
        }
        // Every name of a picture or recording leads to one.
        let kinds: HashMap<_, _> = self.assets.iter().map(|a| (a.id.as_str(), a.kind)).collect();
        let pictures = self.characters.iter().map(|c| (format!("character {}", c.id), &c.image_asset_ids))
            .chain(self.scenes.iter().map(|s| (format!("scene {}", s.id), &s.image_asset_ids)))
            .chain(self.props.iter().map(|p| (format!("prop {}", p.id), &p.image_asset_ids)))
            .chain(self.clips.iter().map(|c| (format!("clip {}", c.id), &c.reference_asset_ids)))
            .flat_map(|(at, ids)| ids.iter().map(move |id| (at.clone(), id)))
            .chain(self.clips.iter().flat_map(|c| [&c.first_frame_asset_id, &c.last_frame_asset_id].into_iter().flatten().map(|id| (format!("clip {}", c.id), id))));
        for (at, id) in pictures {
            if kinds.get(id.as_str()) != Some(&AssetKind::Image) {
                wrong(format!("{at}: there is no image asset called {id}"));
            }
        }
        let recordings = self.characters.iter().filter_map(|c| Some((format!("character {}", c.id), c.voice_asset_id.as_ref()?)))
            .chain([&self.audio.asset_id, &self.audio.conditioning_asset_id].into_iter().flatten().map(|id| ("audio".into(), id)))
            .chain(self.sound_cues.iter().map(|c| (format!("sound cue {}", c.id), &c.asset_id)))
            .chain(self.clips.iter().flat_map(|c| &c.dialogue).filter_map(|l| Some((format!("line {}", l.id), &l.recording.as_ref()?.asset_id))));
        for (at, id) in recordings {
            if kinds.get(id.as_str()) != Some(&AssetKind::Audio) {
                wrong(format!("{at}: there is no audio asset called {id}"));
            }
        }
        let (mode, sync) = (self.audio.mode, self.output() == Output::Sync);
        if self.music.is_some() && mode != AudioMode::Lines {
            wrong("music: a score needs audio mode lines. Lay other music with a sound cue".into());
        }
        if let Some(m) = &self.music && let (from, to) = (m.start_frame.unwrap_or(0), m.end_frame.unwrap_or(self.frames())) && !(from < to && to <= self.frames()) {
            wrong("music: it must start before it ends, inside the film".into());
        }
        if sync && mode == AudioMode::Native {
            wrong("audio: output_mode sync needs a recording: mode lines or source_track".into());
        }
        if self.audio.conditioning_asset_id.is_some() && !sync {
            wrong("audio: conditioning_asset_id needs output_mode sync".into());
        }
        for c in self.characters.iter().filter(|c| c.voice_text.is_some() && c.voice_asset_id.is_none()) {
            wrong(format!("character {}: voice_text needs the voice_asset_id of the recording it describes", c.id));
        }
        for (at, text) in self.prose() {
            if prompt::marked(text) {
                wrong(format!("{at}: leave out <Picture 1>, <d> and similar marks. They are added when the prompt is made"));
            }
        }
        if self.frames() > LONGEST_FILM {
            wrong(format!("the film is {:.0} s, and one plan holds at most {} s. Make another chapter", self.seconds(), LONGEST_FILM / 24));
        }
        for c in self.clips.iter().filter(|c| c.video.as_ref().is_some_and(|v| !inside(v))) {
            wrong(format!("clip {}: video must be a path inside the plan's folder", c.id));
        }
        self.clips.iter().for_each(|clip| self.clip_problems(clip, &mut wrong));
        self.cue_problems(&mut wrong);
        found
    }

    /// Text that goes into prompts, and where it is.
    fn prose(&self) -> impl Iterator<Item = (String, &str)> {
        let style = self.style.iter().map(|s| ("style".to_string(), s.as_str()));
        let cast = self.characters.iter().flat_map(|c| [&c.name, &c.description].map(|t| (format!("character {}", c.id), t.as_str())));
        let props = self.props.iter().flat_map(|p| [&p.name, &p.description].map(|t| (format!("prop {}", p.id), t.as_str())));
        let scenes = self.scenes.iter().flat_map(|s| [&s.description, &s.camera_axis, &s.continuity].map(|t| (format!("scene {}", s.id), t.as_str())));
        let clips = self.clips.iter().flat_map(|c| {
            let own = [&c.summary, &c.continuity_in, &c.continuity_out, &c.atmosphere, &c.sound, &c.quiet].map(|t| (format!("clip {}", c.id), t.as_str()));
            let lines = c.dialogue.iter().map(|l| (format!("line {}", l.id), l.delivery.as_str()));
            let shots = c.shots.iter().flat_map(|s| [&s.camera, &s.action, &s.sound].into_iter().chain(s.listener_actions.iter().map(|l| &l.action)).map(|t| (format!("shot {}", s.id), t.as_str())));
            own.into_iter().chain(c.beat.iter().map(|b| (format!("clip {}", c.id), b.as_str()))).chain(lines).chain(shots)
        });
        style.chain(cast).chain(props).chain(scenes).chain(clips)
    }

    fn clip_problems(&self, clip: &Clip, wrong: &mut impl FnMut(String)) {
        let at = format!("clip {}", clip.id);
        let refs = &clip.reference_asset_ids;
        if (clip.frames - 5) % 17 != 0 {
            let near = ((clip.frames - 5) as f64 / 17.0).round() as i64 * 17 + 5;
            wrong(format!("{at}: {} frames cannot be made. The nearest is {near}. A full clip is 345", clip.frames));
        }
        let Some(scene) = self.scene(clip) else { return wrong(format!("{at}: there is no scene called {}", clip.scene_id)) };
        if refs.is_empty() && clip.video.is_none() {
            wrong(format!("{at}: it needs at least one picture: of a person in it, or of the place"));
        }
        if refs.len() > 9 {
            wrong(format!("{at}: it uses {} pictures, and the most is 9", refs.len()));
        }
        let missing = |ids: &[String]| ids.iter().filter(|a| !refs.contains(a)).cloned().collect::<Vec<_>>().join(", ");
        let mut bound = |who: String, ids: &[String]| {
            let missing = missing(ids);
            if !missing.is_empty() {
                wrong(format!("{at}: add the pictures of {who} to reference_asset_ids: {missing}"));
            }
        };
        bound(format!("scene {}", scene.id), &scene.image_asset_ids);
        let cast: Vec<_> = distinct(clip.shots.iter().flat_map(|s| &s.visible_character_ids));
        for character in cast.iter().filter_map(|k| self.character(k)) {
            bound(format!("character {}", character.id), &character.image_asset_ids);
        }
        for prop in distinct(clip.shots.iter().flat_map(|s| &s.prop_ids)).into_iter().filter_map(|k| self.prop(k)) {
            bound(format!("prop {}", prop.id), &prop.image_asset_ids);
        }
        for shot in &clip.shots {
            let missing = missing(&shot.reference_asset_ids);
            if !missing.is_empty() {
                wrong(format!("shot {}: these pictures are not in its clip's reference_asset_ids: {missing}", shot.id));
            }
        }

        let mut end = 0;
        for line in &clip.dialogue {
            let at = format!("line {}", line.id);
            let speaker = self.character(&line.character_id);
            if speaker.is_none() {
                wrong(format!("{at}: there is no character called {}", line.character_id));
            }
            if let Some(r) = &line.recording {
                if self.audio.mode != AudioMode::Lines {
                    wrong(format!("{at}: a recording of its own needs audio mode lines"));
                }
                if r.source_end_seconds.is_some_and(|e| e <= r.source_start_seconds) || r.speech_seconds.is_some_and(|[a, b]| a >= b) {
                    wrong(format!("{at}: its recording must start before it ends"));
                }
            } else if self.audio.mode != AudioMode::SourceTrack && speaker.is_some_and(|c| c.voice_asset_id.is_none()) {
                wrong(format!("{at}: character {} speaks, so it needs a voice_asset_id", line.character_id));
            }
            if !(end <= line.start_frame && line.start_frame < line.end_frame && line.end_frame <= clip.frames) {
                wrong(format!("{at}: lines must follow each other inside the clip, without overlapping"));
            }
            if format!("{}{}", line.text, line.spoken_text.as_deref().unwrap_or("")).contains(['<', '>']) {
                wrong(format!("{at}: use plain text, without < or >"));
            }
            if self.audio.mode == AudioMode::Lines && line.recording.is_none() && self.spoken(line).trim().chars().count() > 500 {
                wrong(format!("{at}: one line holds at most 500 characters. Make two"));
            }
            if let Some(t) = &line.timing {
                let (needs, has) = (t.spoken_words / t.words_per_second + t.pause_seconds + t.buffer_seconds, (line.end_frame - line.start_frame) as f64 / FPS);
                if needs > has {
                    wrong(format!("{at}: it needs about {needs:.2} s and has {has:.2} s"));
                }
            }
            end = line.end_frame;
        }

        let speakers = distinct(clip.dialogue.iter().map(|l| &l.character_id)).len();
        if self.audio.mode == AudioMode::Native && speakers > 3 {
            wrong(format!("{at}: with audio mode native, at most 3 people speak in a clip"));
        }

        let mut cursor = 0;
        for shot in &clip.shots {
            self.shot_problems(clip, shot, cursor, wrong);
            cursor = shot.end_frame;
        }
        if cursor != clip.frames {
            wrong(format!("{at}: the last shot ends at frame {cursor}, and the clip at {}", clip.frames));
        }
        for r in &clip.audio_repairs {
            let at = format!("{at}: the audio repair at frame {}", r.start_frame);
            if self.output() != Output::Native {
                wrong(format!("{at} changes the clip's own sound, which is not used with output_mode sync"));
            }
            if !(r.start_frame < r.end_frame && r.end_frame <= clip.frames) {
                wrong(format!("{at} must start before it ends, inside the clip"));
            }
            let set = r.gain_db.is_some() || r.lowpass_hz.is_some();
            if (r.action == RepairKind::Soften) != set {
                wrong(format!("{at}: soften needs gain_db, lowpass_hz or both, and mute takes neither"));
            }
        }
    }

    fn shot_problems(&self, clip: &Clip, shot: &Shot, cursor: i64, wrong: &mut impl FnMut(String)) {
        let at = format!("shot {}", shot.id);
        if shot.start_frame != cursor || shot.end_frame > clip.frames || shot.end_frame <= cursor {
            wrong(format!("{at}: shots must follow each other through the whole clip, without gaps. This one should start at frame {cursor}"));
        } else if shot.end_frame - cursor < SHORTEST_SHOT {
            wrong(format!("{at}: a shot lasts at least 1 second. Join it to the next one"));
        }
        let visible: HashSet<_> = shot.visible_character_ids.iter().map(String::as_str).collect();
        let offscreen: HashSet<_> = shot.offscreen_speaker_ids.iter().map(String::as_str).collect();
        for id in shot.visible_character_ids.iter().chain(&shot.offscreen_speaker_ids) {
            match self.character(id) {
                None => wrong(format!("{at}: there is no character called {id}")),
                Some(c) if visible.contains(id.as_str()) && c.image_asset_ids.is_empty() => wrong(format!("{at}: {id} is seen, so {id} needs a picture")),
                _ => {}
            }
        }
        for id in shot.prop_ids.iter().filter(|k| self.prop(k).is_none()) {
            wrong(format!("{at}: there is no prop called {id}"));
        }
        if visible.intersection(&offscreen).next().is_some() {
            wrong(format!("{at}: a character cannot be both seen and off screen"));
        }
        if shot.code_note.is_some() && shot.made_by.is_none_or(|m| m == MadeBy::Video) {
            wrong(format!("{at}: with a code_note, set made_by to video_code or code"));
        }
        let focus = shot.focus_character_id.as_deref();
        if focus.is_some_and(|f| !visible.contains(f)) {
            wrong(format!("{at}: focus_character_id must be someone seen in the shot"));
        }
        let speaking: HashSet<_> = clip.heard(shot.start_frame, shot.end_frame).map(|l| l.character_id.as_str()).collect();
        for id in speaking.iter().filter(|k| !visible.contains(*k) && !offscreen.contains(*k)) {
            wrong(format!("{at}: {id} speaks in it. Add {id} to visible_character_ids or offscreen_speaker_ids"));
        }
        let listeners: Vec<_> = shot.listener_actions.iter().map(|l| l.character_id.as_str()).collect();
        for id in &listeners {
            if !visible.contains(id) || listeners.iter().filter(|l| l == &id).count() > 1 {
                wrong(format!("{at}: listener_actions names {id}, who must be seen, once"));
            }
            if speaking.contains(id) {
                wrong(format!("{at}: {id} is in listener_actions and speaks in the same shot"));
            }
        }
        match (shot.kind, focus) {
            (ShotKind::Speaker | ShotKind::Reaction, None) => wrong(format!("{at}: this kind of shot needs a focus_character_id")),
            (ShotKind::Speaker, Some(f)) if !speaking.contains(f) => wrong(format!("{at}: it is a speaker shot of {f}, who has no line in it")),
            (ShotKind::Reaction, Some(f)) if speaking.contains(f) => wrong(format!("{at}: it is a reaction shot of {f}, who speaks in it")),
            (ShotKind::Reaction, Some(f)) if !listeners.contains(&f) => wrong(format!("{at}: say how {f} reacts, in listener_actions")),
            _ => {}
        }
        if clip.dialogue.iter().any(|l| shot.camera.contains(&l.text) || shot.action.contains(&l.text)) {
            wrong(format!("{at}: spoken words belong only in dialogue"));
        }
    }

    fn cue_problems(&self, wrong: &mut impl FnMut(String)) {
        let total = self.frames() as f64;
        let mut groups: HashMap<&str, (Option<f64>, Option<Over>)> = HashMap::new();
        for cue in &self.sound_cues {
            let at = format!("sound cue {}", cue.id);
            if let Some(group) = &cue.level_group {
                let level = (cue.level_db, cue.level_over);
                if cue.level_db.is_none() || *groups.entry(group).or_insert(level) != level {
                    wrong(format!("{at}: every cue of level_group {group} needs the same level_db"));
                }
            }
            if self.audio.mode == AudioMode::Native && !self.cue_after(cue) {
                wrong(format!("{at}: with audio mode native it needs placement post"));
            }
            if cue.made() && (cue.kind == CueKind::Music || cue.caption.is_some() || cue.placed() != Placement::Post || cue.frames.is_none()) {
                wrong(format!("{at}: a sound made with ntense/sound is an ambience or effect with frames and placement post, without a caption"));
            }
            if [&self.audio.asset_id, &self.audio.conditioning_asset_id].into_iter().flatten().any(|a| *a == cue.asset_id) {
                wrong(format!("{at}: it plays the film's own recording"));
            }
            match self.clips.iter().find(|c| c.id == cue.clip_id) {
                None => wrong(format!("{at}: there is no clip called {}", cue.clip_id)),
                Some(clip) if cue.start_frame >= clip.frames as f64 => wrong(format!("{at}: it must start inside clip {}", clip.id)),
                _ => {}
            }
            if cue.description.contains(['<', '>']) {
                wrong(format!("{at}: use plain text, without < or >"));
            }
            if cue.source_end_seconds.is_some_and(|e| e <= cue.source_start_seconds) {
                wrong(format!("{at}: source_end_seconds must come after source_start_seconds"));
            }
            if cue.repeat && cue.frames.is_none() {
                wrong(format!("{at}: with loop it needs frames, for how long it plays"));
            }
            if cue.level_over == Some(Over::File) && cue.level_db.is_none() {
                wrong(format!("{at}: level_over needs level_db"));
            }
            if let Some(frames) = cue.frames {
                if self.cue_start(cue) + frames > total {
                    wrong(format!("{at}: it runs past the end of the film"));
                }
                if cue.fade_in_frames + cue.fade_out_frames > frames {
                    wrong(format!("{at}: its fades are longer than it is"));
                }
            }
        }
    }
}

/// Whether a path stays inside the plan's folder.
fn inside(name: &str) -> bool {
    !(name.trim().is_empty() || name.starts_with('/') || name.contains([':', '\\']) || name.split('/').any(|p| p == ".."))
}

/// `1 problem`, `2 problems`.
pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// A pattern used many times.
macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: std::sync::LazyLock<fancy_regex::Regex> = std::sync::LazyLock::new(|| fancy_regex::Regex::new($text).expect(stringify!($name)));
    };
}
pub(super) use pattern;

/// Whether a pattern is anywhere in a text.
pub fn has(pattern: &LazyLock<Regex>, text: &str) -> bool {
    pattern.is_match(text).unwrap_or(false)
}
