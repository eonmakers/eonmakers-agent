//! The prompt for each clip, made from the plan, and what that prompt asks to be seen and heard.
use super::plan::{Angle, AudioMode, Clip, Cue, CueKind, Movement, Output, Performance, Plan, Profile, Role, Sampling, Shot, Size, distinct, has, pattern};
use fancy_regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The most characters that the video model takes.
pub const LONGEST: usize = 30_000;

pattern!(MARK, r"<(?:Picture|Audio|Video|Subject)\s*\d+>|<d>");
pattern!(SPOKEN, r"(?s)<d>.*?</d>");
pattern!(READABLE, r#""([^"\n]*\w[^"\n]*)"|“([^”\n]*\w[^”\n]*)”"#);
pattern!(QUOTED, r#""([^"\n]+)"|“([^”\n]+)”"#);

/// Text that carries marks which only this module writes.
pub fn marked(text: &str) -> bool {
    has(&MARK, text)
}
pub fn readable(text: &str) -> bool {
    has(&READABLE, text)
}

/// Text that ends in exactly one sentence mark.
fn sentence(text: &str) -> String {
    let text = text.trim_end();
    let core = text.trim_end_matches(['"', '\'', '”', '’', ')']);
    if core.ends_with(['.', '!', '?', '…']) { text.into() } else { format!("{text}.") }
}
fn bare(text: &str) -> &str {
    text.trim_end_matches('.')
}
fn lower(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}

/// A frame as `MM:SS.mmm`.
pub fn stamp(frame: f64) -> String {
    let ms = (frame * 1000.0 / 24.0).round_ties_even() as i64;
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

/// The shot's size, angle and movement as one phrase.
pub fn framing(shot: &Shot) -> String {
    let size = shot.size.map(|s| match s {
        Size::ExtremeWide => "Extreme wide shot",
        Size::Wide => "Wide shot",
        Size::Full => "Full shot",
        Size::Medium => "Medium shot",
        Size::MediumClose => "Medium close-up",
        Size::CloseUp => "Close-up",
        Size::ExtremeCloseUp => "Extreme close-up",
        Size::Insert => "Insert shot",
    });
    let angle = shot.angle.map(|a| match a {
        Angle::EyeLevel => "eye level",
        Angle::Low => "low angle",
        Angle::High => "high angle",
        Angle::Overhead => "overhead",
        Angle::Dutch => "dutch angle",
        Angle::OverShoulder => "over the shoulder",
        Angle::Pov => "point of view",
    });
    let movement = shot.movement.map(|m| match m {
        Movement::Locked => "locked camera",
        Movement::Pan => "slow pan",
        Movement::Tilt => "slow tilt",
        Movement::PushIn => "slow push-in",
        Movement::PullOut => "slow pull-out",
        Movement::Dolly => "dolly move",
        Movement::Tracking => "tracking move",
        Movement::Handheld => "gentle handheld",
        Movement::Crane => "crane move",
    });
    let phrase = [size, angle, movement].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let mut chars = phrase.chars();
    chars.next().map_or_else(String::new, |c| format!("{}{}.", c.to_uppercase(), chars.as_str()))
}

/// The clip asks for small letters to be drawn correctly, which takes about twice as long.
pub fn direct(plan: &Plan, clip: &Clip) -> bool {
    let asked = clip.text_sampling.or(plan.render.text_sampling);
    plan.render.profile == Profile::Prod
        && (clip.text_sampling == Some(Sampling::Direct) || (asked != Some(Sampling::Upscale) && readable(&SPOKEN.replace_all(&compose(plan, clip), ""))))
}

/// The ambience and effects that the clip's own sound follows, at the clip's times.
fn events(plan: &Plan, clip: &Clip) -> Vec<String> {
    let (from, to) = plan.span(clip);
    let mut events = vec![];
    for cue in plan.cues().into_iter().filter(|c| c.kind != CueKind::Music && !plan.cue_after(c)) {
        let start = plan.cue_start(cue);
        let end = cue.frames.map(|f| start + f);
        let until = end.filter(|e| *e < to).map(|e| format!(" until {}", stamp(e - from))).unwrap_or_default();
        let heard = format!("{until}, {}: {}.", cue.kind.name(), bare(&cue.description));
        if from <= start && start < to {
            events.push(format!("From {}{heard}", stamp(start - from)));
        } else if start < from && end.is_some_and(|e| e > from) {
            events.push(format!("Continuing from {}{heard}", stamp(0.0)));
        }
    }
    events
}

/// The prompt for one clip.
pub fn compose(plan: &Plan, clip: &Clip) -> String {
    let empty = String::new();
    let scene = plan.scene(clip);
    let picture: HashMap<_, _> = clip.reference_asset_ids.iter().enumerate().map(|(i, a)| (a.as_str(), format!("<Picture {}>", i + 1))).collect();
    let pictures = |ids: &[String]| ids.iter().filter_map(|a| picture.get(a.as_str())).cloned().collect::<Vec<_>>().join(", ");
    let speaking = distinct(clip.dialogue.iter().map(|l| l.character_id.as_str()));
    let speaker: HashMap<_, _> = speaking.iter().enumerate().map(|(i, k)| (*k, format!("(S{})", i + 1))).collect();
    let seen = clip.cast();
    let cast: Vec<_> = plan.characters.iter().enumerate().filter(|(_, c)| seen.contains(c.id.as_str()) || speaker.contains_key(c.id.as_str())).collect();
    let subject: HashMap<_, _> = cast.iter().map(|(i, c)| (c.id.as_str(), format!("<Subject {}>", i + 1))).collect();
    let subject = |id: &str| subject.get(id).unwrap_or(&empty);

    let recorded = plan.audio.mode != AudioMode::Native;
    let sync = recorded && plan.output() == Output::Sync;
    let (from, to) = plan.span(clip);
    // Recorded effects are laid over the clip, so it makes none of its own.
    let laid = plan.sound_cues.iter().any(|c| c.made() && matches!(plan.cue_span(c), (a, b) if a < to && b > from));
    let role = plan.role();
    let follows_music = recorded && role != Role::Dialogue;

    let mut subjects = vec![];
    if let Some(style) = &plan.style {
        subjects.push(format!("Visual style: {}.", bare(style)));
    }
    for (_, c) in &cast {
        let bound = pictures(&c.image_asset_ids);
        let identity = if c.image_asset_ids.is_empty() {
            " Voice only; never visible.".into()
        } else if bound.is_empty() {
            " Heard only in this clip; never visible in it.".into()
        } else {
            format!(" Identity from {bound}.")
        };
        subjects.push(format!("{} is {}: {}{identity}", subject(&c.id), c.name, sentence(&c.description)));
    }
    for p in distinct(clip.shots.iter().flat_map(|s| &s.prop_ids)).into_iter().filter_map(|k| plan.prop(k)) {
        subjects.push(format!("Prop {}: {}. Appearance from {}.", p.name, bare(&p.description), pictures(&p.image_asset_ids)));
    }
    if let Some(s) = scene {
        let look = if s.image_asset_ids.is_empty() { String::new() } else { format!(" Appearance from {}.", pictures(&s.image_asset_ids)) };
        subjects.push(format!("Environment: {}{look} Camera axis: {} Set continuity: {}", sentence(&s.description), sentence(&s.camera_axis), sentence(&s.continuity)));
    }
    let voice: HashMap<_, _> = speaking.iter().enumerate().map(|(i, k)| (*k, format!("<Audio {}>", i + 1))).collect();
    if sync {
        subjects.push("The target audio stream contains the timed recording. Match the visible performance to its spoken or sung events.".into());
    } else if recorded {
        let content = match role { Role::Music => "instrumental music", Role::Dialogue => "dialogue", Role::Soundtrack => "soundtrack" };
        subjects.push(format!("<Audio 1> is the clip-local {content} reference, beginning at local time zero. It guides the native H3 audio."));
    } else {
        subjects.extend(speaking.iter().map(|k| format!("{} is the canonical voice-timbre reference for {} {}.", voice[k], subject(k), speaker[k])));
    }

    let mut kept: Vec<_> = cast.iter().filter(|(_, c)| !pictures(&c.image_asset_ids).is_empty())
        .map(|(_, c)| format!("{}: fully_preserved - facial identity and wardrobe remain consistent across every shot.", subject(&c.id))).collect();
    kept.push(match (sync, recorded, role) {
        (true, ..) => "Match the supplied target recording and its silences.",
        (_, true, Role::Music) => "<Audio 1>: reference - follow the music's beat, rhythm, instruments and style.",
        (_, true, _) => "<Audio 1>: reference - follow the audible content, vocal timbres and local timing of this excerpt.",
        _ => "Preserve each designated canonical vocal identity without copying audition words.",
    }.into());

    let mut detail = vec![sentence(&clip.summary)];
    if !clip.continuity_in.is_empty() {
        detail[0] += &format!(" Continuity in: {}", sentence(&clip.continuity_in));
    }
    if !clip.atmosphere.is_empty() {
        detail.push(format!("Atmosphere: {}.", bare(&clip.atmosphere)));
    }
    let language = match plan.audio.language.as_deref() { Some("ZH") => "Chinese", Some("JA") => "Japanese", Some("ES") => "Spanish", _ => "English" };
    for (i, shot) in clip.shots.iter().enumerate() {
        let (start, end) = (shot.start_frame, shot.end_frame);
        let first = i == 0;
        let head = if first { "[Shot 1]".into() } else { format!("[Shot {}] At {}, hard cut to", i + 1, stamp(start as f64)) };
        let visible = shot.visible_character_ids.iter().map(|k| subject(k).as_str()).collect::<Vec<_>>().join(", ");
        let visible = if visible.is_empty() { "hands/props with no visible face" } else { &visible };
        let focus = shot.focus_character_id.as_ref().map(|k| format!(" Focus: {}.", subject(k))).unwrap_or_default();
        let camera = if first { &shot.camera } else { shot.camera.strip_prefix("Hard cut to ").unwrap_or(&shot.camera) };
        let frame = if first { framing(shot) } else { lower(&framing(shot)) };
        let camera = [frame.as_str(), camera].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
        let props = shot.prop_ids.iter().filter_map(|k| plan.prop(k)).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
        let props = if props.is_empty() { props } else { format!(" Props in frame: {props}.") };
        let sound = if shot.sound.is_empty() || sync || laid { String::new() } else { format!(" Sound: {}.", bare(&shot.sound)) };
        detail.push(format!("{head} {camera} Visible cast: {visible}.{focus}{props} Until {}: {}{sound}", stamp(end as f64), shot.action));
        detail.extend(shot.listener_actions.iter().map(|l| format!("{} listens with closed lips: {}", subject(&l.character_id), l.action)));
        for line in clip.dialogue.iter().filter(|l| start <= l.start_frame && l.start_frame < end) {
            let who = line.character_id.as_str();
            let how = match (sync, recorded, role) {
                (true, ..) => "follows the exact recorded vocal event".into(),
                (_, true, Role::Music) => "performs the designated vocal event in a native H3 voice".into(),
                (_, true, _) => "follows the corresponding vocal event and voice timbre in <Audio 1>".into(),
                _ => format!("uses the voice identity from {}", voice[who]),
            };
            let sings = if line.performance == Some(Performance::Singing) { " and sings the supplied melody with precise vocal articulation" } else { "" };
            let words = if sync { &line.text } else { line.spoken_text.as_ref().unwrap_or(&line.text) };
            detail.push(format!("From {} to {}, {} {} {how}{sings}: <d>[{language}] {words}</d> Delivery: {}",
                stamp(line.start_frame as f64), stamp(line.end_frame as f64), subject(who), speaker[who], sentence(&line.delivery)));
        }
        detail.extend(clip.heard(start, end).filter(|l| shot.offscreen_speaker_ids.contains(&l.character_id))
            .map(|l| format!("{} is audible off-screen during this shot; the visible listener's lips remain closed.", speaker[l.character_id.as_str()])));
    }
    let out = if clip.continuity_out.is_empty() { String::new() } else { format!("Continuity out: {} ", sentence(&clip.continuity_out)) };
    detail.push(format!("{out}Only the stated speaker moves their lips during each vocal event. Preserve the explicit camera cuts."));

    let talks = !clip.dialogue.is_empty();
    let mut sound = String::from(if sync {
        "Use the complete supplied recording and its silences unchanged."
    } else if laid && talks {
        "Only the scripted voices, clean and isolated against silence."
    } else if laid {
        "Silent scene. Keep the audio track silent."
    } else if recorded && role == Role::Music && talks {
        "Generate the designated dialogue and physical sounds motivated by the visible action."
    } else if recorded && talks {
        "Generate the designated dialogue and scene sounds, following the corresponding audible events in <Audio 1>."
    } else if recorded {
        "Generate only physical sounds motivated by the visible action; keep this scene wordless."
    } else if !clip.sound.is_empty() {
        "Exactly the scripted dialogue."
    } else {
        "Exactly the scripted dialogue, with restrained scene ambience."
    });
    if !clip.sound.is_empty() && !sync && !laid {
        sound += &format!(" Scene sound: {}.", bare(&clip.sound));
    }
    let events = if sync { vec![] } else { events(plan, clip) };
    if !events.is_empty() {
        sound += &format!(" Timed sound events in <Audio 1>: {}", events.join(" "));
    }
    // Effects make the recording a soundtrack without bringing any music to follow.
    let no_music = (plan.music.is_some() || !plan.sound_cues.is_empty()) && role == Role::Soundtrack && plan.audio.mode != AudioMode::SourceTrack
        && !plan.score_followed() && !plan.sound_cues.iter().any(|c| c.kind == CueKind::Music && !plan.cue_after(c));
    let music = if !follows_music || no_music {
        "None."
    } else if sync {
        "Use the supplied target soundtrack; no separate score is generated."
    } else {
        "Follow the music in <Audio 1> with the same beat, rhythm, instruments and style. The music is already in progress at local time zero and continues through the final frame."
    };
    let task = if sync || (!recorded && !talks) { "[reference generation] " } else { "[reference generation + audio reference] " };
    [
        ("subject_definitions", subjects.join("\n")),
        ("summary", format!("{task}{}", clip.summary)),
        ("retention_analysis", kept.join("\n")),
        ("detailed_description", detail.join("\n")),
        ("overall_soundscape", sound),
        ("non_diegetic_music", music.into()),
    ].map(|(name, text)| format!("{name}:\n{text}")).join("\n\n")
}

/// The readable text that a shot's prompt asks for.
pub fn lettering(plan: &Plan, clip: &Clip, shot: &Shot, prompt: &str) -> Vec<String> {
    let mut texts = vec![&shot.camera, &shot.action];
    texts.extend(shot.listener_actions.iter().map(|l| &l.action));
    texts.extend(shot.visible_character_ids.iter().filter_map(|k| plan.character(k)).map(|c| &c.description));
    texts.extend(shot.prop_ids.iter().filter_map(|k| plan.prop(k)).map(|p| &p.description));
    texts.extend(plan.scene(clip).into_iter().flat_map(|s| [&s.description, &s.continuity]));
    texts.extend([&clip.summary, &clip.atmosphere]);
    let found = texts.into_iter().flat_map(|t| QUOTED.captures_iter(t.as_str()).flatten()).filter(|c| prompt.contains(&c[0]));
    distinct(found.filter_map(|c| Some(c.get(1).or(c.get(2))?.as_str().trim().to_string())).filter(|w| !w.is_empty()))
}

pattern!(SOUNDS, r"(?i)\b(?:rings?|ringing|bells?|doorbell|knock\w*|buzz\w*|beep\w*|chime\w*|thunder\w*|rain\w*|wind|winds|footsteps?|siren\w*|crackl\w*|sizzl\w*|hiss\w*|alarms?|applause|laugh\w*|engines?|horns?|creak\w*|slam\w*|bang\w*|clatter\w*|clicks?|clicking|whirr\w*|hums?|humming|hummed|roar\w*|crash\w*|splash\w*|tick\w*|shatter\w*|thud\w*|whistl\w*|bark\w*|chirp\w*|kettle|traffic|cheer\w*|scream\w*|sobs?|sobbing|gasps?|sounds?|noises?|echo\w*|rumbl\w*|waves?|surf|birdsong|fans?|static)\b");
pattern!(MUSIC, r"(?i)\b(?:music|songs?|sings?|singing|score|melody|radio|piano|choir|anthem|guitar|violin|orchestra\w*)\b");
pattern!(ANYTHING, r"\w");
pattern!(CLAUSE, r"(?<=[.;!?])\s+|[,:]\s+|\s+(?:while|as|then|but)\s+");

/// Whether the text names music.
pub fn musical(text: &str) -> bool {
    has(&MUSIC, text)
}

/// Short clauses that name a sound, in order: at most three.
fn phrases<'a>(texts: impl IntoIterator<Item = &'a String>, words: &LazyLock<Regex>) -> Vec<String> {
    const SIZE: usize = 42;
    let mut found: Vec<String> = vec![];
    for clause in texts.into_iter().flat_map(|t| CLAUSE.split(t).flatten()) {
        let Ok(Some(_)) = words.find(clause) else { continue };
        let mut clause = clause.trim().trim_end_matches(['.', ';', '!', '?']).trim_matches(['"', '“', '”']).to_string();
        let length = clause.chars().count();
        if length > SIZE {
            let hit = words.find(&clause).ok().flatten().map_or(0, |m| clause[..m.start()].chars().count());
            let begin = hit.saturating_sub(12).min(length - SIZE);
            let part: String = clause.chars().skip(begin).take(SIZE).collect();
            clause = format!("{}{}…", if begin > 0 { "…" } else { "" }, part.trim());
        }
        clause = lower(&clause);
        if !clause.is_empty() && !found.contains(&clause) {
            found.push(clause);
        }
        if found.len() == 3 {
            break;
        }
    }
    found
}

/// What is heard in a clip, in a few words: made with the clip, and laid over it.
pub struct Heard {
    pub soundscape: String,
    pub music: String,
    pub tunes: Vec<String>,
    pub sounds: Vec<Vec<String>>,
    pub laid_tunes: Vec<String>,
    pub laid_sounds: Vec<Vec<String>>,
}

pub fn heard(plan: &Plan, clip: &Clip, prompt: &str) -> Heard {
    let (before, music) = prompt.rsplit_once("\n\nnon_diegetic_music:\n").unwrap_or((prompt, ""));
    let soundscape = before.rsplit_once("\n\noverall_soundscape:\n").map_or("", |(_, s)| s);
    let (at, end) = plan.span(clip);
    let cues = |from: f64, to: f64, music: bool, laid: bool| -> Vec<String> {
        let plays = |c: &&Cue| {
            let start = plan.cue_start(c);
            start < to && start + c.frames.unwrap_or(1.0) > from
        };
        distinct(plan.cues().into_iter().filter(|c| (c.kind == CueKind::Music) == music && plan.cue_after(c) == laid).filter(plays).map(|c| lower(bare(&c.description))))
    };
    let add = |to: &mut Vec<String>, more: Vec<String>| more.into_iter().for_each(|m| if !to.contains(&m) { to.push(m) });
    let mood = [&clip.atmosphere, &clip.summary];
    let actions = |s: &'_ Shot| [&s.action].into_iter().chain(s.listener_actions.iter().map(|l| &l.action)).cloned().collect::<Vec<_>>();

    let mut tunes = cues(at, end, true, false);
    if tunes.is_empty() && !matches!(music.trim(), "" | "None.") {
        tunes.push(match (&plan.music, plan.audio.mode) { (Some(_), _) => "the score", (_, AudioMode::SourceTrack) => "the song", _ => "the music" }.into());
    }
    let acted: Vec<_> = clip.shots.iter().flat_map(actions).collect();
    add(&mut tunes, phrases([&clip.sound].into_iter().chain(mood).chain(&acted), &MUSIC));
    let mut laid_tunes = if plan.score_after() { vec!["the score".to_string()] } else { vec![] };
    laid_tunes.extend(cues(at, end, true, true));
    let (mut sounds, mut laid_sounds) = (vec![], vec![]);
    for shot in &clip.shots {
        let (from, to) = (at + shot.start_frame as f64, at + shot.end_frame as f64);
        let mut named = cues(from, to, false, false);
        add(&mut named, phrases([&shot.sound, &clip.sound], &ANYTHING));
        add(&mut named, phrases(actions(shot).iter().chain(mood), &SOUNDS));
        named.truncate(3);
        sounds.push(named);
        let mut laid = cues(from, to, false, true);
        laid.truncate(3);
        laid_sounds.push(laid);
    }
    tunes.truncate(3);
    laid_tunes.truncate(3);
    Heard { soundscape: soundscape.into(), music: music.into(), tunes, sounds, laid_tunes, laid_sounds }
}
