//! Everything heard in a film: its voices, lines, score and cues, made or read, and put in place.
//! What is made is kept in `made/` beside the plan, named by its request, so it is made only once.
use super::plan::{Audio, AudioMode, Cue, CueKind, Gate, Line, Music, Output, Over, Plan, count};
use super::sound::{self, Layer, Piece, RATE, Sound};
use crate::job::{Maker, Request};
use crate::{Result, job};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LINE_TRIES: i64 = 3;
const SCORE_TRIES: i64 = 2;
/// How long one recording may take, apart from its time in the queue.
const LIMIT: Duration = Duration::from_secs(60 * 60);

/// A line as it was recorded.
pub struct Take {
    pub id: String,
    /// First sample in the film.
    pub at: usize,
    /// Where the words start and end in the film, in seconds.
    pub words: (f64, f64),
    pub sound: Sound,
    pub fits: bool,
    /// The earliest end_frame that leaves room for it.
    pub end_frame: i64,
    pub problems: Vec<String>,
    pub tries: usize,
}
pub struct Voice {
    pub file: PathBuf,
    pub removed_seconds: f64,
}
pub struct Score {
    pub seconds: f64,
    pub covers: bool,
}
pub struct Placed {
    pub at: usize,
    pub sound: Sound,
}
pub struct Heard {
    pub takes: Vec<Take>,
    pub voices: HashMap<String, Voice>,
    pub score: Option<Score>,
    pub cues: Vec<Placed>,
    pub pieces: Vec<Piece>,
    /// What the speakers follow, when it is not the dialogue in the mix.
    pub performance: Option<Sound>,
}

pub struct Studio<'a> {
    plan: &'a Plan,
    files: &'a HashMap<String, PathBuf>,
    pub maker: Maker,
}

impl<'a> Studio<'a> {
    /// `files` are the plan's assets that exist. `folder` holds the plan.
    pub fn new(plan: &'a Plan, files: &'a HashMap<String, PathBuf>, folder: &Path) -> Self {
        Studio { plan, files, maker: Maker::new(folder.join("made")) }
    }

    fn file(&self, id: &str) -> Result<&Path> {
        self.files.get(id).map(PathBuf::as_path).ok_or_else(|| format!("the recording {id} is missing"))
    }

    // ---- voices and lines

    /// The voice of everyone whose words are made, without long silences.
    pub fn voices(&self) -> Result<HashMap<String, Voice>> {
        let mut voices = HashMap::new();
        if self.plan.audio.mode == AudioMode::SourceTrack {
            return Ok(voices);
        }
        for line in self.plan.clips.iter().flat_map(|c| &c.dialogue).filter(|l| l.recording.is_none()) {
            let Some(who) = self.plan.character(&line.character_id).filter(|c| !voices.contains_key(&c.id)) else { continue };
            let file = self.file(who.voice_asset_id.as_deref().unwrap_or_default())?;
            let recorded = sound::read(file)?;
            let tight = sound::tighten(&recorded).filter(|_| self.plan.audio.condition_voices != Some(false));
            let length = sound::seconds(tight.as_ref().unwrap_or(&recorded).len());
            if self.plan.audio.mode == AudioMode::Lines && who.voice_text.is_some() && length > 30.05 {
                return Err(format!("the voice of {} lasts {length:.1} s. Use a recording of at most 30 s, with only its words in voice_text", who.id));
            }
            let voice = match tight {
                None => Voice { file: file.into(), removed_seconds: 0.0 },
                Some(tight) => {
                    let bytes = sound::wav(&tight);
                    let file = self.maker.made.join("voices").join(format!("{}-{}.wav", who.id, &job::sha256(&bytes)[..12]));
                    if !file.is_file() {
                        save(&file, &bytes)?;
                    }
                    Voice { file, removed_seconds: sound::seconds(recorded.len() - tight.len()) }
                }
            };
            voices.insert(who.id.clone(), voice);
        }
        Ok(voices)
    }

    fn line(&self, voices: &HashMap<String, Voice>, clip: usize, n: usize, attempt: i64) -> Result<Request> {
        let line = &self.plan.clips[clip].dialogue[n];
        let voice = voices.get(&line.character_id).ok_or_else(|| format!("line {} has no voice", line.id))?;
        let language = match self.plan.audio.language.as_deref() { Some("ZH") => "Chinese", Some("JA") => "Japanese", Some("ES") => "Spanish", _ => "English" };
        let mut input = json!({
            "text": self.plan.spoken(line).trim(), "audio_url": job::file_input(&voice.file)?, "language": language,
            "seed": (self.plan.line_seed(line) + attempt * 7919) % 2_147_483_648,
        });
        if let Some(words) = self.plan.character(&line.character_id).and_then(|c| c.voice_text.as_ref()) {
            input["reference_text"] = words.as_str().into();
        }
        self.maker.request("ntense/speech/voice-clone", "lines", &line.id, input)
    }

    fn lines(&self) -> impl Iterator<Item = (usize, usize, i64, &Line)> {
        self.plan.placed().enumerate().flat_map(|(c, (at, clip))| clip.dialogue.iter().enumerate().map(move |(n, l)| (c, n, at, l)))
    }

    fn recorded(&self, voices: &HashMap<String, Voice>, clip: usize, n: usize, at: i64, line: &Line) -> Result<Take> {
        let pause = line.timing.as_ref().map_or(0.0, |t| t.pause_seconds);
        let (sound, problems, tries) = best(&self.maker, &self.plan.spoken(line), pause, |attempt| self.line(voices, clip, n, attempt))?;
        let start = sound::frames((at + line.start_frame) as f64);
        let end = start + sound.len();
        Ok(take(line, at, start, (start, end), sound, problems, tries))
    }

    fn supplied(&self, at: i64, line: &Line) -> Result<Option<Take>> {
        let Some(r) = &line.recording else { return Ok(None) };
        let how = self.plan.mix.dialogue.as_ref();
        let mut sound = sound::read(self.file(&r.asset_id)?)?;
        let whole = r.level_over == Some(Over::File);
        within(&format!("line {}", line.id), &sound, r.source_start_seconds, r.source_end_seconds)?;
        if whole {
            sound::finish(&mut sound, how);
        }
        let mut sound = excerpt(sound, r.source_start_seconds, r.source_end_seconds);
        if !whole {
            sound::finish(&mut sound, how);
        }
        if !sound.iter().flatten().any(|v| *v != 0.0) {
            return Err(format!("the recording of line {} is empty", line.id));
        }
        sound::louder(&mut sound, r.gain_db);
        let start = (at + line.start_frame) as f64 / 24.0 + r.delay_seconds;
        // A recording that starts before the film loses that part.
        sound.drain(..sound::samples(-start).min(sound.len()));
        let length = sound::seconds(sound.len());
        let [from, to] = r.speech_seconds.unwrap_or([0.0, length]);
        let words = (sound::samples(start + from), sound::samples(start + to.min(length)));
        Ok(Some(take(line, at, sound::samples(start), words, sound, vec![], 0)))
    }

    // ---- score

    fn score_request(&self, music: &Music, attempt: i64) -> Result<Request> {
        let (from, to) = self.window(music);
        let input = json!({
            "prompt": music.caption, "lyrics": music.lyrics, "max_duration": ((to - from) as f64 / 24.0).ceil() + 2.0,
            "seed": (music.seed.unwrap_or(15505) + attempt) % 2_147_483_648,
        });
        self.maker.request("ntense/music", "music", "score", input)
    }
    /// The film frames that the score plays under.
    fn window(&self, music: &Music) -> (i64, i64) {
        (music.start_frame.unwrap_or(0), music.end_frame.unwrap_or(self.plan.frames()))
    }
    /// A score that can be used. One that is broken or too short is made again, once.
    fn score(&self, music: &Music) -> Result<(Score, Sound)> {
        let (from, to) = self.window(music);
        let needed = (to - from) as f64 / 24.0 - 1.0;
        let mut longest: Option<(Score, Sound)> = None;
        for attempt in 0..SCORE_TRIES {
            let sound = sound::read(&self.maker.get(&self.score_request(music, attempt)?, LIMIT)?).unwrap_or_default();
            let clipped = sound.iter().flatten().filter(|v| v.abs() >= 0.9999).count() > sound.len() / 100;
            if !sound.iter().flatten().any(|v| v.abs() > 1e-5) || clipped {
                continue;
            }
            let seconds = sound::seconds(sound.len());
            let covers = seconds >= needed;
            if longest.as_ref().is_none_or(|(s, _)| seconds > s.seconds) {
                longest = Some((Score { seconds, covers }, sound));
            }
            if covers || music.allow_short {
                break;
            }
        }
        longest.ok_or_else(|| "both recordings of the score are silent or distorted. Change its caption or seed".into())
    }

    // ---- everything

    /// What still has to be made, in words. Empty when everything is here.
    pub fn missing(&self) -> Result<String> {
        let voices = self.voices()?;
        let lines = self.lines().filter(|(.., l)| self.plan.audio.mode == AudioMode::Lines && l.recording.is_none())
            .map(|(c, n, ..)| self.line(&voices, c, n, 0)).collect::<Result<Vec<_>>>()?;
        let lines = lines.iter().filter(|r| job::made(&r.out).is_none()).count();
        let score = self.plan.music.as_ref().map(|m| self.score_request(m, 0)).transpose()?.is_some_and(|r| job::made(&r.out).is_none());
        Ok([(lines > 0).then(|| count(lines, "line")), score.then(|| "the score".into())].into_iter().flatten().collect::<Vec<_>>().join(" and "))
    }

    pub fn record(&self) -> Result<Heard> {
        let plan = self.plan;
        let film = sound::frames(plan.frames() as f64);
        let voices = self.voices()?;
        // Files that are here are read before anything is asked for, so a bad one costs nothing.
        let mut cues = vec![];
        for cue in plan.cues() {
            let at = sound::frames(plan.cue_start(cue));
            cues.push((cue, at, self.cue(cue, film.saturating_sub(at))?));
        }
        let supplied = self.lines().map(|(.., at, line)| self.supplied(at, line)).collect::<Result<Vec<_>>>()?;
        let (mut takes, mut pieces, mut performance) = (vec![], vec![], None);
        match plan.audio.mode {
            // The words are first heard in the clips.
            AudioMode::Native => {}
            AudioMode::SourceTrack => {
                let Audio { asset_id, conditioning_asset_id, .. } = &plan.audio;
                let track = |id: &str| -> Result<Sound> {
                    let mut sound = sound::read(self.file(id)?)?;
                    if sound.len() < film {
                        return Err(format!("the recording {id} lasts {:.2} s, and the film {:.2} s", sound::seconds(sound.len()), plan.seconds()));
                    }
                    sound.truncate(film);
                    Ok(sound)
                };
                pieces.push(Piece { layer: Layer::Line, laid: false, at: 0, sound: track(asset_id.as_deref().unwrap_or_default())? });
                performance = conditioning_asset_id.as_deref().map(track).transpose()?;
            }
            AudioMode::Lines => {
                let mut first = Vec::new();
                if let Some(music) = &plan.music {
                    first.push(self.score_request(music, 0)?);
                }
                for (c, n, _, line) in self.lines() {
                    if line.recording.is_none() {
                        first.push(self.line(&voices, c, n, 0)?);
                    }
                }
                job::batch::prefetch(&self.maker, &first, LIMIT)?;
                for ((c, n, at, line), supplied) in self.lines().zip(supplied) {
                    let take = match supplied {
                        Some(take) => take,
                        None => self.recorded(&voices, c, n, at, line)?,
                    };
                    pieces.push(Piece { layer: Layer::Line, laid: false, at: take.at, sound: take.sound.clone() });
                    takes.push(take);
                }
            }
        }
        // Everything but the lines gets quieter while someone speaks.
        let slots: Vec<_> = self.lines().map(|(_, _, at, l)| (at + l.start_frame, at + l.end_frame)).collect();
        let speech: Vec<_> = if takes.is_empty() { slots.iter().map(|(a, b)| (*a as f64 / 24.0, *b as f64 / 24.0)).collect() } else { takes.iter().map(|t| t.words).collect() };
        let mut shapes: Vec<(f64, Vec<f32>)> = vec![];
        let mut duck = |sound: &mut Sound, at: usize, depth: f64| {
            if !shapes.iter().any(|(d, _)| *d == depth) {
                shapes.push((depth, sound::ducking(&speech, &slots, film, depth, &plan.mix.duck)));
            }
            if let Some((_, shape)) = shapes.iter().find(|(d, _)| *d == depth) {
                sound::shape(sound, &shape[at.min(film)..]);
            }
        };

        let mut score = None;
        if let Some(music) = &plan.music {
            let (made, mut sound) = self.score(music)?;
            let (from, to) = self.window(music);
            sound.truncate(sound::frames((to - from) as f64));
            sound::louder(&mut sound, music.gain_db.unwrap_or(-18.0));
            sound::fade(&mut sound, music.fade_in_frames.unwrap_or(24) as f64 / 24.0, music.fade_out_frames.unwrap_or(72) as f64 / 24.0);
            let at = sound::frames(from as f64);
            duck(&mut sound, at, music.duck_db.unwrap_or(CueKind::Music.duck()));
            pieces.push(Piece { layer: Layer::Music, laid: plan.score_after(), at, sound });
            score = Some(made);
        }

        self.level_groups(&mut cues);
        let mut placed = vec![];
        for (cue, at, mut sound) in cues {
            sound::louder(&mut sound, cue.gain_db);
            placed.push(Placed { at, sound: sound.clone() });
            duck(&mut sound, at, cue.duck_db.unwrap_or(cue.kind.duck()));
            let layer = match cue.kind { CueKind::Music => Layer::Music, _ if cue.caption.is_some() => Layer::Voice, _ => Layer::Sound };
            pieces.push(Piece { layer, laid: plan.cue_after(cue), at, sound });
        }
        Ok(Heard { takes, voices, score, cues: placed, pieces, performance })
    }

    /// A cue as long as it plays, before its gain.
    fn cue(&self, cue: &Cue, room: usize) -> Result<Sound> {
        let mut sound = sound::read(self.file(&cue.asset_id)?)?;
        let whole = cue.level_over == Some(Over::File);
        let played = cue.frames.filter(|_| cue.made() && !cue.repeat).map(|f| cue.source_start_seconds + f / 24.0);
        within(&format!("sound cue {}", cue.id), &sound, cue.source_start_seconds, cue.source_end_seconds.into_iter().chain(played).reduce(f64::max))?;
        if let Some(db) = cue.level_db.filter(|_| whole) {
            sound::level(&mut sound, db);
        }
        if let Some(lift) = &cue.lift {
            sound::lift(&mut sound, lift);
        }
        let mut sound = excerpt(sound, cue.source_start_seconds, cue.source_end_seconds);
        if let Some(db) = cue.level_db.filter(|_| !whole && cue.level_group.is_none()) {
            sound::level(&mut sound, db);
        }
        if let Some(frames) = cue.frames {
            let length = sound::frames(frames);
            if cue.repeat {
                sound = sound::repeat(&sound, length);
            }
            sound.truncate(length);
        }
        sound.truncate(room);
        sound::fade(&mut sound, cue.fade_in_frames / 24.0, cue.fade_out_frames / 24.0);
        Ok(sound)
    }

    /// Cues cut from one piece of music get one level, measured over all of them.
    fn level_groups(&self, cues: &mut [(&Cue, usize, Sound)]) {
        let mut groups: Vec<_> = cues.iter().filter_map(|(c, ..)| Some((c.level_group.clone()?, c.level_db?))).filter(|(g, _)| !g.is_empty()).collect();
        groups.sort_by(|a, b| a.0.cmp(&b.0));
        groups.dedup_by(|a, b| a.0 == b.0);
        for (group, db) in groups {
            let mut members: Vec<_> = cues.iter_mut().filter(|(c, ..)| c.level_group.as_ref() == Some(&group)).collect();
            let first = members.iter().map(|(_, at, _)| *at).min().unwrap_or(0);
            let last = members.iter().map(|(_, at, s)| at + s.len()).max().unwrap_or(0);
            let mut together: Sound = vec![[0.0; 2]; last - first];
            for (_, at, sound) in &members {
                for (to, from) in together[at - first..].iter_mut().zip(sound) {
                    *to = [to[0] + from[0], to[1] + from[1]];
                }
            }
            let change = db - 20.0 * sound::level_of(&together).log10();
            members.iter_mut().for_each(|(_, _, sound)| sound::louder(sound, change));
        }
    }
}

/// The best recording of some words. One with problems is made again, twice at most.
/// Returns its spoken part, what is still wrong with it, and how many were made.
pub fn best(maker: &Maker, text: &str, pause: f64, request: impl Fn(i64) -> Result<Request>) -> Result<(Sound, Vec<String>, usize)> {
    let mut best: Option<(_, Sound, Vec<String>)> = None;
    let mut tries = 0;
    for attempt in 0..LINE_TRIES {
        let whole = sound::read(&maker.get(&request(attempt)?, LIMIT)?)?;
        let speech = sound::listen(&whole);
        let problems = speech.problems(text, pause);
        tries += 1;
        let done = problems.is_empty();
        // Fewest problems first, then the least silence, in milliseconds.
        let score = (problems.len(), (speech.stalled() * 1000.0).round() as u64);
        if best.as_ref().is_none_or(|(b, ..)| score < *b) {
            best = Some((score, sound::spoken(&whole, &speech), problems));
        }
        if done {
            break;
        }
    }
    best.map(|(_, sound, problems)| (sound, problems, tries)).ok_or_else(|| "nothing was recorded".into())
}

fn take(line: &Line, clip_at: i64, at: usize, words: (usize, usize), sound: Sound, problems: Vec<String>, tries: usize) -> Take {
    let start = sound::frames((clip_at + line.start_frame) as f64);
    let needs = (words.1.saturating_sub(start) as f64 / RATE as f64 * 24.0 + 0.001).ceil() as i64;
    Take {
        id: line.id.clone(), at, words: (sound::seconds(words.0), sound::seconds(words.1)), sound,
        fits: words.1 <= sound::frames((clip_at + line.end_frame) as f64), end_frame: line.start_frame + needs, problems, tries,
    }
}

/// Check that the times are inside the recording.
fn within(who: &str, sound: &Sound, from: f64, to: Option<f64>) -> Result<()> {
    let length = sound::seconds(sound.len());
    if from >= length || to.is_some_and(|t| t > length + 0.05) {
        return Err(format!("{who}: its recording lasts {length:.2} s, and the plan uses {from:.2} to {:.2} s of it", to.unwrap_or(length)));
    }
    Ok(())
}

/// The part of a recording between two times.
fn excerpt(mut sound: Sound, from: f64, to: Option<f64>) -> Sound {
    sound.truncate(to.map_or(usize::MAX, sound::samples));
    sound.drain(..sound::samples(from).min(sound.len()));
    sound
}

pub fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let part = path.with_extension("part");
    path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&part, bytes)).and_then(|()| fs::rename(&part, path)).map_err(|e| format!("{}: {e}", path.display()))
}

impl Heard {
    /// The sound that the speakers follow: the lines, or a recording that the plan gives for it.
    pub fn dialogue(&self, film: usize) -> Sound {
        self.performance.clone().unwrap_or_else(|| sound::mix(film, self.pieces.iter().filter(|p| p.layer == Layer::Line)))
    }
    /// The sound given to the clips as they are made. Its level never depends on the rest of the film,
    /// so changing one clip leaves the others as they are.
    pub fn followed(&self, plan: &Plan) -> Sound {
        let film = sound::frames(plan.frames() as f64);
        if plan.output() == Output::Sync {
            return self.dialogue(film);
        }
        let mut sound = sound::mix(film, self.pieces.iter().filter(|p| !p.laid));
        if let Some(master) = &plan.mix.master {
            sound::limit(&mut sound, Some(master));
        }
        sound
    }
}

/// Whether a recording with problems stops the film from being made.
pub fn strict(plan: &Plan) -> bool {
    plan.audio.gate != Some(Gate::Report)
}
