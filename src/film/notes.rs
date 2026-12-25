//! Things in a plan that have spoiled finished films. A note never stops a plan: fix it, or leave it on purpose.
use super::plan::{AudioMode, Character, Clip, CueKind, MadeBy, Movement, Orientation, Output, Pacing, Performance, Placement, Plan, RepairKind, Role, Shot, ShotKind, Size, distinct, has, pattern};
use super::prompt::{direct, musical, readable};
use fancy_regex::{Regex, escape};
use std::collections::{BTreeSet, HashMap, HashSet};

pub struct Note {
    pub about: &'static str,
    pub places: Vec<String>,
    pub advice: &'static str,
}

const FULL_CLIP: i64 = 311;
const TAIL: i64 = 24;
const CHAPTER: i64 = 2880;

type Check = fn(&Plan) -> Vec<String>;
#[rustfmt::skip]
const CHECKS: &[(&str, Check, &str)] = &[
    ("Short clips", short_clips, "A short clip takes nearly as long to make as a full one, and each clip starts with a hard cut. Fill it toward 345 frames with 2 or 3 shots, or join it to the next clip."),
    ("Unusual shot lengths", shot_lengths, "The usual length is 4 to 8 s: transition 2 to 6, narrative 4 to 8, payoff 4 to 10. Check that the cut has a reason."),
    ("Lines close to a cut", tight_tails, "Leave 1 s after a line, or its end can be cut off and the next shot can start with a moving mouth."),
    ("Locked shots that move", moving_locked, "The camera text describes a move. Keep one of the two."),
    ("End pictures with people", end_pictures, "The clip ends on a picture and also uses pictures of a person. Look at the face at the end of the finished clip."),
    ("Short chapter", short_chapter, "A chapter usually runs 2 to 3 minutes. Check that it ends on its beat."),
    ("No music", unscored, "Add the score or a music cue, or say in the clip's `quiet` why it is silent."),
    ("No sound design", undesigned, "Add ambience and effect cues, or say in the clip's `quiet` why it is silent."),
    ("Weather made with the clip", weather, "Rain, wind and hissing come out as flat noise. Lay a recorded ambience over the clip as a cue with placement post, and take the weather out of `sound`."),
    ("Music that changes at a cut", drifting, "Each clip makes its own version of it. Use placement post, or keep it inside one clip."),
    ("Voices without a body", bodiless, "The silent person in the shot will mouth the words. Make the voice an effect cue."),
    ("Open mouths", parted, "Someone silent with a parted or opening mouth looks like they are talking. Write: lips pressed together and jaw still."),
    ("Silent faces", loose_faces, "Write \"lips pressed together and jaw still for the whole shot\". \"Closed lips\" alone has not worked."),
    ("Sound text that can be spoken", spoken_sounds, "Phrases such as \"nothing else\" have been said aloud. Name only the sounds."),
    ("Things ruled out by name", negatives, "What is named tends to appear, even after \"no\". Describe what is there: a clear, empty sky."),
    ("Long silences around lines", silences, "They get filled with repeated or made-up lines. Shorten the clip, or give the silence a shot of its own with its `sound`."),
    ("Lines told twice", retold, "A summary or shot that retells a line makes it heard again. Describe what is seen."),
    ("Lines that open alike", echoes, "Two people opening with the same words has caused repeats. Put a cut between them, or reword one."),
    ("Crowded shots", crowded, "Three or more lines by different people in one shot get repeated or shifted. Give the last ones their own shot."),
    ("Clips with some text", mixed_text, "A clip with readable text takes about twice as long. Put the shots without text in another clip if the story allows."),
    ("Speakers not centred", uncentred, "In an upright film add to the camera: centred in the frame, the whole head inside the frame with clear space on both sides."),
    ("People at the side", sides, "In an upright film the edge can cut a face in half. Centre the person, and give direction by where they look."),
    ("Text in a description", lettered, "The description goes into every clip with this person or prop, so all of them take twice as long. Quote the text only in the shots that show it."),
    ("Summaries that describe speech", spoken_summaries, "Their words have been spoken aloud. Describe only what is seen."),
    ("Close-ups without a background", bare_closeups, "The plain grey of the reference picture can show through. Say what is behind the face."),
    ("Mutes over a face", muted, "The voice goes but the mouth keeps moving. Cut the part out, or make the clip again."),
    ("Very close faces", tight_faces, "A face over half the frame looks too close. Use medium_close, \"framed from the chest up, space above the head\", or give the reason in `close_view`."),
    ("Pictures of people not seen", unseen, "Their portraits can appear in the shot. Show them, or make their line an effect cue with a `caption`."),
    ("Pictures nobody uses", unused_pictures, "Name them in a prop of the shot that shows them, or take them out of `reference_asset_ids`."),
    ("Names of people not on screen", absent_names, "A name can add that person. Leave names out of the style and scenes, and describe where an absent person is."),
    ("People nobody can be", unbound_people, "A stranger appears for words such as \"the girl\". Add the character to `visible_character_ids`, or describe only the place."),
    ("Devices without a picture", devices, "They often get a real brand's logo. Make the device a prop with a picture of an unbranded one."),
    ("Teenagers called girl or boy", teens, "They come out as small children. Write \"a young woman\" or \"a young man\" of that age."),
    ("People seen only from behind", faceless, "Their portraits can appear at the start. Take the portraits out of the clip, or turn a face to the camera."),
    ("Signs and screens without their text", surfaces, "Quote every word that can be read, or say that the surface is blank."),
    ("People with one voice", shared_voices, "Viewers tell people apart by their voices. Give each their own `voice_asset_id`."),
];

pub fn notes(plan: &Plan) -> Vec<Note> {
    CHECKS.iter().map(|(about, check, advice)| Note { about, places: check(plan), advice }).filter(|n| !n.places.is_empty()).collect()
}

fn shared_voices(plan: &Plan) -> Vec<String> {
    let voice = |c: &Character| c.voice_asset_id.clone();
    let all = &plan.characters;
    all.iter().enumerate().filter_map(|(i, c)| all[..i].iter().find(|o| voice(c).is_some() && voice(o) == voice(c)).map(|o| format!("{} and {}", o.id, c.id))).collect()
}
fn shots(plan: &Plan) -> impl Iterator<Item = (&Clip, &Shot)> {
    plan.clips.iter().flat_map(|c| c.shots.iter().map(move |s| (c, s)))
}
/// The shots that pass a test.
fn which(plan: &Plan, test: impl Fn(&Clip, &Shot) -> bool) -> Vec<String> {
    shots(plan).filter(|(c, s)| test(c, s)).map(|(_, s)| format!("shot {}", s.id)).collect()
}
fn clips(plan: &Plan, test: impl Fn(&Clip) -> bool) -> Vec<String> {
    plan.clips.iter().filter(|c| test(c)).map(|c| format!("clip {}", c.id)).collect()
}
fn begins(shot: &Shot, frame: i64) -> bool {
    shot.start_frame <= frame && frame < shot.end_frame
}
fn seen(shot: &Shot) -> HashSet<&str> {
    shot.visible_character_ids.iter().map(String::as_str).collect()
}
fn speakers(clip: &Clip) -> HashSet<&str> {
    clip.dialogue.iter().map(|l| l.character_id.as_str()).collect()
}
fn offscreen(clip: &Clip) -> HashSet<&str> {
    clip.shots.iter().flat_map(|s| &s.offscreen_speaker_ids).map(String::as_str).collect()
}
fn pictured(plan: &Plan, id: &str) -> bool {
    plan.character(id).is_some_and(|c| !c.image_asset_ids.is_empty())
}
fn acting(shot: &Shot) -> String {
    format!("{} {}", shot.camera, shot.action)
}

// ---- lengths

fn short_clips(plan: &Plan) -> Vec<String> {
    let all = &plan.clips[..plan.clips.len() - 1];
    all.iter().filter(|c| c.frames < FULL_CLIP).map(|c| format!("clip {} ({:.1} s)", c.id, c.frames as f64 / 24.0)).collect()
}
fn shot_lengths(plan: &Plan) -> Vec<String> {
    let usual = |c: &Clip| match c.pacing { Some(Pacing::Transition) => 48..=144, Some(Pacing::Payoff) => 96..=240, _ => 96..=192 };
    shots(plan).map(|(c, s)| (c, s, s.end_frame - s.start_frame)).filter(|(c, _, n)| !usual(c).contains(n)).map(|(_, s, n)| format!("shot {} ({:.1} s)", s.id, n as f64 / 24.0)).collect()
}
fn tight_tails(plan: &Plan) -> Vec<String> {
    let ends = |s: &Shot, end: i64| s.start_frame < end && end <= s.end_frame && s.end_frame - end < TAIL;
    shots(plan).flat_map(|(c, s)| c.dialogue.iter().filter(move |l| ends(s, l.end_frame) && l.performance != Some(Performance::Singing)).map(move |l| format!("line {} ({:.2} s)", l.id, (s.end_frame - l.end_frame) as f64 / 24.0))).collect()
}
pattern!(MOVING, r"(?i)\b(pan|pans|panning|tilt|tilts|zoom|zooms|dolly|tracking|push(?:es)?[- ]in|pull(?:s)?[- ]out|crane|handheld)\b");
fn moving_locked(plan: &Plan) -> Vec<String> {
    which(plan, |_, s| s.movement == Some(Movement::Locked) && has(&MOVING, &s.camera))
}
fn end_pictures(plan: &Plan) -> Vec<String> {
    clips(plan, |c| c.last_frame_asset_id.is_some() && c.cast().iter().any(|k| pictured(plan, k)))
}
fn short_chapter(plan: &Plan) -> Vec<String> {
    plan.chapter.iter().filter(|_| plan.frames() < CHAPTER).map(|c| format!("chapter {} ({:.1} s)", c.index, plan.seconds())).collect()
}

// ---- sound

/// Whether a cue that passes the test plays during the clip.
fn covered(plan: &Plan, clip: &Clip, test: impl Fn(&super::plan::Cue) -> bool) -> bool {
    let (from, to) = plan.span(clip);
    plan.sound_cues.iter().filter(|c| test(c)).any(|c| matches!(plan.cue_span(c), (a, b) if a < to && b > from))
}
fn unscored(plan: &Plan) -> Vec<String> {
    let song = plan.audio.mode == AudioMode::SourceTrack && plan.audio.reference_role != Some(Role::Dialogue);
    if plan.music.is_some() || song {
        return vec![];
    }
    clips(plan, |c| {
        let named = [&c.sound, &c.atmosphere, &c.summary].into_iter().chain(c.shots.iter().flat_map(|s| [&s.action, &s.sound])).any(|t| musical(t));
        c.quiet.is_empty() && !named && !covered(plan, c, |q| q.kind == CueKind::Music)
    })
}
fn undesigned(plan: &Plan) -> Vec<String> {
    if plan.audio.mode == AudioMode::SourceTrack {
        return vec![];
    }
    let own = |c: &Clip| plan.output() == Output::Native && (!c.sound.is_empty() || c.shots.iter().any(|s| !s.sound.is_empty()));
    clips(plan, |c| c.quiet.is_empty() && !own(c) && !covered(plan, c, |q| q.kind != CueKind::Music))
}
pattern!(WEATHER, r"(?i)\b(?:rain\w*|downpour|drizzle|storm\w*|thunderstorm|wind(?!ow|screen|shield)\w*|gusts?|gale|blizzard|hiss(?:es|ing)?|sizzl\w*|black snow|surf|waves? crash\w*)\b");
fn weather(plan: &Plan) -> Vec<String> {
    if plan.output() != Output::Native {
        return vec![];
    }
    let words = |c: &Clip| -> BTreeSet<String> {
        [&c.sound].into_iter().chain(c.shots.iter().map(|s| &s.sound)).flat_map(|t| WEATHER.find_iter(t).flatten()).map(|m| m.as_str().to_lowercase()).collect()
    };
    plan.clips.iter().map(|c| (c, words(c))).filter(|(c, w)| !w.is_empty() && !covered(plan, c, |q| q.kind == CueKind::Ambience && q.placed() == Placement::Post))
        .map(|(c, w)| format!("clip {} ({})", c.id, w.into_iter().collect::<Vec<_>>().join(", "))).collect()
}
fn drifting(plan: &Plan) -> Vec<String> {
    if plan.output() == Output::Sync {
        return vec![];
    }
    let mut found = vec![];
    if plan.score_followed() && plan.clips.len() > 1 {
        found.push("the score".into());
    }
    for cue in plan.sound_cues.iter().filter(|c| c.kind == CueKind::Music && c.placed() == Placement::Reference) {
        let (from, to) = plan.cue_span(cue);
        if plan.clips.iter().map(|c| plan.span(c)).filter(|(a, b)| *a < to && *b > from).count() > 1 {
            found.push(format!("cue {}", cue.id));
        }
    }
    found
}
fn muted(plan: &Plan) -> Vec<String> {
    let face = |s: &&Shot| !s.visible_character_ids.is_empty() && s.kind != ShotKind::Insert;
    plan.clips.iter().flat_map(|c| c.audio_repairs.iter().filter(|r| r.action == RepairKind::Mute).flat_map(move |r| {
        c.shots.iter().filter(face).filter(|s| s.start_frame < r.end_frame && r.start_frame < s.end_frame).map(move |s| format!("clip {} frames {}-{} over shot {}", c.id, r.start_frame, r.end_frame, s.id))
    })).collect()
}

// ---- mouths and voices

fn bodiless(plan: &Plan) -> Vec<String> {
    if plan.output() != Output::Sync {
        return vec![];
    }
    which(plan, |c, s| {
        let talking: HashSet<_> = c.heard(s.start_frame, s.end_frame).map(|l| l.character_id.as_str()).collect();
        talking.iter().any(|k| !pictured(plan, k)) && seen(s).difference(&talking).next().is_some()
    })
}
pattern!(PARTED, r"(?i)\b(?:parted lips|lips (?:are |stay |remain |slightly )?part(?:ed|s)?|opens? (?:her|his|their) mouth|(?:her|his|their) mouth (?:opens|falls open|is open)|mouths? (?:the words|silently))\b");
fn parted(plan: &Plan) -> Vec<String> {
    which(plan, |c, s| {
        let talking: HashSet<_> = c.heard(s.start_frame, s.end_frame).map(|l| l.character_id.as_str()).collect();
        let all_talk = !s.visible_character_ids.is_empty() && seen(s).is_subset(&talking);
        !all_talk && (has(&PARTED, &s.action) || s.listener_actions.iter().any(|l| has(&PARTED, &l.action)))
    })
}
pattern!(HELD, r"(?i)\b(?:lips? (?:are |stay |stays |remain |remains )?(?:pressed|sealed|shut)|mouth (?:is |stays |stay |remains )?(?:shut|closed)|jaw (?:is |stays |remains )?(?:completely )?still|still jaw)\b");
fn loose_faces(plan: &Plan) -> Vec<String> {
    let close = |s: &Shot| matches!(s.size, None | Some(Size::ExtremeCloseUp | Size::CloseUp | Size::MediumClose | Size::Medium));
    which(plan, |c, s| close(s) && s.visible_character_ids.iter().any(|k| {
        let held = has(&HELD, &s.camera) || has(&HELD, &s.action) || s.listener_actions.iter().any(|l| l.character_id == *k && has(&HELD, &l.action));
        !speakers(c).contains(k.as_str()) && !held
    }))
}
pattern!(SPEAKABLE, r"(?i)\b(?:nothing (?:else|more)|that'?s (?:all|it)|only (?:silence|quiet))\b");
fn spoken_sounds(plan: &Plan) -> Vec<String> {
    plan.clips.iter().flat_map(|c| [(format!("clip {}", c.id), &c.sound)].into_iter().chain(c.shots.iter().map(|s| (format!("shot {}", s.id), &s.sound))))
        .filter_map(|(at, text)| Some(format!("{at}: \"{}\"", SPEAKABLE.find(text).ok()??.as_str()))).collect()
}
fn silences(plan: &Plan) -> Vec<String> {
    let (lead, gap, after) = (60, 72, 84);
    let mut found = vec![];
    for clip in &plan.clips {
        let lines = &clip.dialogue;
        let (Some(first), Some(last)) = (lines.first(), lines.last()) else { continue };
        let mut gaps = vec![];
        if lines.len() > 1 {
            gaps.push((0, first.start_frame, lead, "before the first line".to_string()));
        }
        gaps.extend(lines.windows(2).map(|w| (w[0].end_frame, w[1].start_frame, gap, format!("between {} and {}", w[0].id, w[1].id))));
        gaps.push((last.end_frame, clip.frames, after, format!("after the last line ({})", last.id)));
        for (from, to, limit, place) in gaps.into_iter().filter(|(a, b, limit, _)| b - a >= *limit) {
            // A silence in shots of its own, with their sound named, is on purpose.
            let (mut beside, mut unnamed) = (0, false);
            for shot in &clip.shots {
                let inside = to.min(shot.end_frame) - from.max(shot.start_frame);
                if inside <= 0 {
                    continue;
                }
                if lines.iter().any(|l| begins(shot, l.start_frame)) {
                    beside += inside;
                } else if shot.sound.trim().is_empty() {
                    unnamed = true;
                }
            }
            if beside >= limit || unnamed {
                found.push(format!("clip {}: {:.1} s {place}", clip.id, (to - from) as f64 / 24.0));
            }
        }
    }
    found
}
const COMMON: &str = "the and you your was were what that this with have has for are not but she her his him they them how its it's just one did didn't don't all can will would there their from about into only very really been being then than when who why where i'm i've you're we're it's that's let's our out off too yes now here asks ask says say tells tell answers answer replies reply";
pattern!(WORD, r"[a-z']+");
pattern!(SPEECH, r"(?i)\b(?:asks?|asking|says?|saying|tells?|telling|answers?|replies|reply|repeats?|whispers?|shouts?|explains?|insists?|wonders?|demands?)\b");
fn words(text: &str) -> HashSet<String> {
    let text = text.to_lowercase().replace('’', "'");
    WORD.find_iter(&text).flatten().map(|m| m.as_str().to_string()).filter(|w| w.len() >= 3 && !COMMON.split(' ').any(|c| c == w)).collect()
}
fn retold(plan: &Plan) -> Vec<String> {
    let mut found = vec![];
    for clip in &plan.clips {
        let lines: Vec<_> = clip.dialogue.iter().map(|l| (&l.id, words(&l.text))).filter(|(_, w)| w.len() >= 2).collect();
        let places = [(format!("clip {}", clip.id), clip.summary.clone())].into_iter().chain(clip.shots.iter().map(|s| (format!("shot {}", s.id), acting(s))));
        for (at, text) in places {
            for said in text.split(['.', ';', ':', '!', '?']).filter(|t| has(&SPEECH, t)).map(words) {
                let told = |w: &HashSet<String>| { let shared = w.intersection(&said).count(); shared >= 2 && shared * 2 >= w.len() };
                found.extend(lines.iter().filter(|(_, w)| told(w)).map(|(id, _)| format!("{at} retells {id}")));
            }
        }
    }
    distinct(found)
}
fn echoes(plan: &Plan) -> Vec<String> {
    let opening = |text: &str| WORD.find_iter(&text.to_lowercase()).flatten().take(2).map(|m| m.as_str().to_string()).collect::<Vec<_>>();
    plan.clips.iter().flat_map(|c| c.dialogue.windows(2)).filter_map(|w| {
        let (a, b) = (opening(&w[0].text), opening(&w[1].text));
        (w[0].character_id != w[1].character_id && a.len() == 2 && a == b).then(|| format!("{} and {}: \"{}\"", w[0].id, w[1].id, a.join(" ")))
    }).collect()
}
fn crowded(plan: &Plan) -> Vec<String> {
    which(plan, |c, s| {
        let inside: Vec<_> = c.dialogue.iter().filter(|l| begins(s, l.start_frame)).map(|l| &l.character_id).collect();
        inside.len() >= 3 && inside.iter().any(|k| *k != inside[0])
    })
}
pattern!(SPEAKING, r"(?i)\b(?:ask|asks|asked|tell|tells|told|say|says|said|answer|answers|answered|reply|replies|replied|whisper|whispers|whispered|polite|politely)\b");
fn spoken_summaries(plan: &Plan) -> Vec<String> {
    if plan.output() != Output::Native { vec![] } else { clips(plan, |c| has(&SPEAKING, &c.summary)) }
}

// ---- what is on screen

pattern!(NEGATIVE, r"(?i)\b(?:no|without|never an?y?|there is no|there are no|nothing(?: is)?(?: yet)?)\s+((?:[a-z-]+\s+){0,2}[a-z-]+)");
pattern!(HARMLESS, r"(?i)^(?:other |more |further |extra )?(?:text|texts|letters?|lettering|writing|words?|logo|logos|captions?|subtitles?|dissolve|crossfade|fade|cut|transition|sound|line|lines|music|speech|dialogue|voice|talking|lip|mouth|movement|motion|change|one|more|people)\b");
fn negatives(plan: &Plan) -> Vec<String> {
    let scenes = plan.scenes.iter().flat_map(|s| [&s.description, &s.continuity].map(|t| (format!("scene {}", s.id), t)));
    let clips = plan.clips.iter().flat_map(|c| [(format!("clip {}", c.id), &c.summary)].into_iter().chain(c.shots.iter().flat_map(|s| [&s.camera, &s.action].map(|t| (format!("shot {}", s.id), t)))));
    scenes.chain(clips).flat_map(|(at, text)| {
        NEGATIVE.captures_iter(text.as_str()).flatten().filter(|m| !has(&HARMLESS, &m[1])).map(|m| format!("{at}: \"{}\"", &m[0])).collect::<Vec<_>>()
    }).collect()
}
fn mixed_text(plan: &Plan) -> Vec<String> {
    let mut found = vec![];
    for clip in plan.clips.iter().filter(|c| direct(plan, c)) {
        let (text, plain): (Vec<_>, Vec<_>) = clip.shots.iter().partition(|s| readable(&format!("{} {}", acting(s), s.sound)));
        if !text.is_empty() && !plain.is_empty() {
            found.push(format!("clip {}: none in {}", clip.id, plain.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", ")));
        }
    }
    found
}
fn lettered(plan: &Plan) -> Vec<String> {
    let cast = plan.characters.iter().map(|c| (&c.id, &c.description));
    let props = plan.props.iter().map(|p| (&p.id, &p.description));
    cast.chain(props).filter(|(_, text)| readable(text)).filter_map(|(id, _)| {
        let shows = |c: &&Clip| c.shots.iter().any(|s| s.visible_character_ids.contains(id) || s.prop_ids.contains(id));
        let own = |c: &&Clip| c.shots.iter().any(|s| readable(&acting(s)));
        let clips: Vec<_> = plan.clips.iter().filter(shows).filter(|c| !own(c) && direct(plan, c)).map(|c| c.id.as_str()).collect();
        (!clips.is_empty()).then(|| format!("{id} ({})", clips.join(", ")))
    }).collect()
}
pattern!(CLOSE, r"(?i)\b(?:extreme close-?up|close-?up|medium close-?up|medium close)\b");
pattern!(BEHIND, r"(?i)\b(?:behind|background|against|backdrop)\b");
fn bare_closeups(plan: &Plan) -> Vec<String> {
    which(plan, |_, s| {
        let close = matches!(s.size, Some(Size::CloseUp | Size::ExtremeCloseUp | Size::MediumClose)) || has(&CLOSE, &s.camera);
        close && !s.visible_character_ids.is_empty() && s.kind != ShotKind::Insert && !has(&BEHIND, &acting(s))
    })
}
pattern!(TIGHT, r"(?i)\b(?:extreme close-?up|(?:face|faces) (?:and shoulders )?fill(?:s|ing)? the frame|from (?:her|his|their) chin to|fills? the frame edge to edge|(?:a little|a bit|slightly) closer|push(?:es|ing)? in)\b");
fn tight_faces(plan: &Plan) -> Vec<String> {
    which(plan, |_, s| {
        let person = !s.visible_character_ids.is_empty() && s.kind != ShotKind::Insert && s.close_view.is_none();
        person && (matches!(s.size, Some(Size::CloseUp | Size::ExtremeCloseUp)) || has(&TIGHT, &s.camera))
    })
}
fn unseen(plan: &Plan) -> Vec<String> {
    plan.clips.iter().filter_map(|c| {
        let bound = |k: &&str| plan.character(k).is_some_and(|p| p.image_asset_ids.iter().any(|a| c.reference_asset_ids.contains(a)));
        let heard: HashSet<_> = speakers(c).union(&offscreen(c)).copied().collect();
        let hidden: BTreeSet<_> = heard.difference(&c.cast()).copied().filter(bound).collect();
        (!hidden.is_empty()).then(|| format!("clip {}: {}", c.id, hidden.into_iter().collect::<Vec<_>>().join(", ")))
    }).collect()
}
fn unused_pictures(plan: &Plan) -> Vec<String> {
    plan.clips.iter().filter_map(|c| {
        let people = c.cast().into_iter().chain(offscreen(c)).chain(speakers(c)).filter_map(|k| plan.character(k)).flat_map(|p| &p.image_asset_ids);
        let props = c.shots.iter().flat_map(|s| &s.prop_ids).filter_map(|k| plan.prop(k)).flat_map(|p| &p.image_asset_ids);
        let used: HashSet<_> = people.chain(props).chain(plan.scene(c).into_iter().flat_map(|s| &s.image_asset_ids)).collect();
        let loose: Vec<_> = c.reference_asset_ids.iter().filter(|a| !used.contains(a)).map(String::as_str).collect();
        (!loose.is_empty()).then(|| format!("clip {}: {}", c.id, loose.join(", ")))
    }).collect()
}
fn absent_names(plan: &Plan) -> Vec<String> {
    let names: Vec<_> = plan.characters.iter().filter_map(|c| Some((c.id.as_str(), Regex::new(&format!(r"\b{}\b", escape(&c.name))).ok()?))).collect();
    let mut found = vec![];
    let mut check = |at: String, text: &str, present: &HashSet<&str>| {
        let hits: Vec<_> = names.iter().filter(|(id, name)| !present.contains(id) && name.is_match(text).unwrap_or(false)).map(|(id, _)| *id).collect();
        if !hits.is_empty() {
            found.push(format!("{at}: {}", hits.join(", ")));
        }
    };
    let nobody = HashSet::new();
    check("style".into(), plan.style.as_deref().unwrap_or(""), &nobody);
    for s in &plan.scenes {
        for (field, text) in [("description", &s.description), ("camera_axis", &s.camera_axis), ("continuity", &s.continuity)] {
            check(format!("scene {} {field}", s.id), text, &nobody);
        }
    }
    for c in &plan.clips {
        let here = c.cast();
        for (field, text) in [("summary", &c.summary), ("atmosphere", &c.atmosphere), ("continuity_in", &c.continuity_in), ("continuity_out", &c.continuity_out)] {
            check(format!("clip {} {field}", c.id), text, &here);
        }
        check(format!("clip {} sound", c.id), &c.sound, &here.iter().copied().chain(offscreen(c)).chain(speakers(c)).collect());
        for s in &c.shots {
            check(format!("shot {} camera", s.id), &s.camera, &seen(s));
            check(format!("shot {} action", s.id), &s.action, &seen(s));
            check(format!("shot {} sound", s.id), &s.sound, &seen(s).into_iter().chain(s.offscreen_speaker_ids.iter().map(String::as_str)).collect());
        }
    }
    found
}
pattern!(PERSON, r"(?i)\b(grandmother|grandfather|schoolgirl|schoolboy|old woman|daughter|grandma|grandpa|toddler|husband|old man|mother|father|child|woman|girl|baby|lady|wife|boy|kid|son|man|mum|mom|dad)(?:s|ren)?\b(?![-'’])");
pattern!(LETTERS, r#""[^"\n]*"|“[^”\n]*”"#);
pattern!(AGE, r"^[^,]{1,60},\s*(\d{1,3})\b");
const YOUNG: [&str; 10] = ["girl", "boy", "child", "kid", "daughter", "son", "schoolgirl", "schoolboy", "toddler", "baby"];
fn unbound_people(plan: &Plan) -> Vec<String> {
    let looks: HashMap<_, _> = plan.characters.iter().map(|c| {
        let age = AGE.captures(c.description.as_str()).ok().flatten().and_then(|m| m[1].parse::<u32>().ok());
        (c.id.as_str(), (c.description.to_lowercase(), age))
    }).collect();
    let fits = |word: &str, id: &str| looks.get(id).is_some_and(|(text, age)| {
        Regex::new(&format!(r"\b{word}")).is_ok_and(|r| r.is_match(text).unwrap_or(false)) || age.is_some_and(|a| if YOUNG.contains(&word) { a < 21 } else { a >= 16 })
    });
    let mut found = vec![];
    let mut check = |at: String, text: &str, present: &HashSet<&str>| {
        let words: BTreeSet<_> = PERSON.captures_iter(&*LETTERS.replace_all(text, "")).flatten().map(|m| m[1].to_lowercase()).collect();
        let loose: Vec<_> = words.into_iter().filter(|w| !present.iter().any(|id| fits(w, id))).collect();
        if !loose.is_empty() {
            found.push(format!("{at}: {}", loose.join(", ")));
        }
    };
    for c in &plan.clips {
        for (field, text) in [("summary", &c.summary), ("continuity_in", &c.continuity_in), ("continuity_out", &c.continuity_out)] {
            check(format!("clip {} {field}", c.id), text, &c.cast());
        }
        for s in &c.shots {
            check(format!("shot {} camera", s.id), &s.camera, &seen(s));
            check(format!("shot {} action", s.id), &s.action, &seen(s));
        }
    }
    found
}
pattern!(AT_SIDE, r"(?i)\b(?:at|on|in)\s+(?:the\s+)?(?:far\s+)?screen[- ](?:left|right)\b|\b(?:at|against)\s+the\s+(?:far\s+)?(?:left|right)\s+edge\b|\bscreen[- ](?:left|right)\s+of\s+cent(?:re|er)\b");
fn sides(plan: &Plan) -> Vec<String> {
    let mut found = vec![];
    if plan.render.orientation == Orientation::Portrait {
        for (c, s) in shots(plan).filter(|(_, s)| s.visible_character_ids.len() == 1) {
            if has(&AT_SIDE, &s.camera) {
                found.push(format!("shot {}", s.id));
            }
            if plan.scene(c).is_some_and(|p| has(&AT_SIDE, &p.camera_axis)) {
                found.push(format!("scene {} camera_axis", c.scene_id));
            }
        }
    }
    distinct(found)
}
pattern!(CENTRED, r"(?i)\bcent(?:red|ered)\b|\b(?:centre|center|middle) of the frame\b");
fn uncentred(plan: &Plan) -> Vec<String> {
    which(plan, |c, s| {
        let alone = plan.render.orientation == Orientation::Portrait && s.visible_character_ids.len() == 1;
        alone && !has(&CENTRED, &s.camera) && c.dialogue.iter().any(|l| begins(s, l.start_frame) && l.character_id == s.visible_character_ids[0])
    })
}
pattern!(DEVICE, r"(?i)\b(?:laptops?|notebook computers?|macbooks?|tablets?|ipads?|smartphones?|phones?|iphones?)\b");
pattern!(OLD_TABLET, r"(?i)\b(?:clay|stone|wax|wooden|bronze)\b[^.;:]{0,20}\btablets?\b");
fn devices(plan: &Plan) -> Vec<String> {
    let shown = |k: &String| plan.prop(k).is_some_and(|p| has(&DEVICE, &format!("{} {}", p.name, p.description)));
    let device = |clip: &Clip, shot: &Shot| {
        let mut words = acting(shot).to_lowercase();
        if clip.shots.iter().any(|s| has(&OLD_TABLET, &acting(s))) {
            words = words.replace("tablet", "");
        }
        has(&DEVICE, &words)
    };
    which(plan, |c, s| s.made_by != Some(MadeBy::Code) && device(c, s) && !s.prop_ids.iter().any(shown))
}
pattern!(TEEN, r"(?i)\b(?:girl|boy)s?\b[^.;:]{0,24}?\b(?:of|aged?)\s+(?:about\s+)?(?:1[3-9]|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen)\b|\b(?:1[3-9]|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen)[- ]year[- ]old (?:girl|boy)s?\b");
fn teens(plan: &Plan) -> Vec<String> {
    plan.clips.iter().flat_map(|c| {
        let own = has(&TEEN, &c.summary).then(|| format!("clip {}", c.id));
        own.into_iter().chain(c.shots.iter().filter(|s| has(&TEEN, &acting(s))).map(|s| format!("shot {}", s.id)))
    }).collect()
}
pattern!(HIDDEN, r"(?i)\b(?:from behind|from the back|seen only from behind|backs? to (?:the )?camera|back view|silhouett\w*|faces? (?:hidden|not seen|unseen))\b");
fn faceless(plan: &Plan) -> Vec<String> {
    plan.clips.iter().filter_map(|c| {
        let turned = |k: &&str| c.shots.iter().filter(|s| s.visible_character_ids.iter().any(|v| v == k)).all(|s| has(&HIDDEN, &acting(s)));
        let backs: BTreeSet<_> = c.cast().into_iter().filter(turned).filter(|k| pictured(plan, k)).collect();
        (!backs.is_empty()).then(|| format!("clip {}: {}", c.id, backs.into_iter().collect::<Vec<_>>().join(", ")))
    }).collect()
}
pattern!(DIRECTION, r"(?i)\b(?:(?:on|off)[- ]screen|screen[- ](?:left|right|direction))\b");
pattern!(SURFACE, r"(?i)\b(?:badges?|name ?tags?|name cards?|billboards?|posters?|banners?|placards?|signboards?|signposts?|(?:street|shop|neon|road|exit|warning) signs?|labels?|screens?|monitors?|whiteboards?|blackboards?|newspapers?|headlines?|(?:number|licen[cs]e) plates?)\b");
pattern!(ACCOUNTED, r#"(?i)"[^"]+"|“[^”]+”|\b(?:unlettered|blank|no (?:writing|text|lettering)|unreadable|illegible|switched off|dark screen|screen is (?:off|dark))\b"#);
fn surfaces(plan: &Plan) -> Vec<String> {
    let used: HashSet<_> = plan.clips.iter().map(|c| &c.scene_id).collect();
    let cast: HashSet<_> = shots(plan).flat_map(|(_, s)| &s.visible_character_ids).collect();
    let props: HashSet<_> = shots(plan).flat_map(|(_, s)| &s.prop_ids).collect();
    let people = plan.characters.iter().filter(|c| cast.contains(&c.id)).map(|c| (format!("character {}", c.id), &c.description));
    let things = plan.props.iter().filter(|p| props.contains(&p.id)).map(|p| (format!("prop {}", p.id), &p.description));
    let places = plan.scenes.iter().filter(|s| used.contains(&s.id)).flat_map(|s| [&s.description, &s.continuity].map(|t| (format!("scene {}", s.id), t)));
    let shot = shots(plan).flat_map(|(_, s)| [&s.camera, &s.action].map(|t| (format!("shot {}", s.id), t)));
    let mut named = HashSet::new();
    people.chain(things).chain(places).chain(shot).filter(|(_, text)| !has(&ACCOUNTED, text)).filter_map(|(at, text)| {
        let word = SURFACE.find(&*DIRECTION.replace_all(text, "")).ok()??.as_str().to_lowercase();
        named.insert(at.clone()).then(|| format!("{at}: {word}"))
    }).collect()
}
