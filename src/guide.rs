//! The guides, built into the program so that they always match its commands.
use crate::Result;

/// Name, when to read it, text.
pub const GUIDES: &[(&str, &str, &str)] = &[
    ("start", "leading someone new: choices at each step, connecting their account, sending the work", include_str!("../guides/start.md")),
    ("remote", "private motion rendering and Blender builds", include_str!("../guides/remote.md")),
    ("media", "making, following and saving media; read first", include_str!("../guides/media.md")),
    ("image", "local pictures and edits: Codex CLI, then agy CLI, then FLUX API", include_str!("../guides/image.md")),
    ("video", "writing a video prompt with references, speech and sound", include_str!("../guides/video.md")),
    ("character", "build or refine a rigged 3D character", include_str!("../guides/character.md")),
    ("person", "keeping a person the same in every clip", include_str!("../guides/person.md")),
    ("screen-text", "signs, screens and other writing seen in a video", include_str!("../guides/screen-text.md")),
    ("speech", "designing a voice and keeping it for a character", include_str!("../guides/speech.md")),
    ("music", "songs and score", include_str!("../guides/music.md")),
    ("sound", "sound effects and ambience", include_str!("../guides/sound.md")),
    ("film", "a film of several clips: the steps, and the mockup the user reviews", include_str!("../guides/film.md")),
    ("film-plan", "a film's plan: clips, shots and lines", include_str!("../guides/film-plan.md")),
    ("film-writing", "a film's shots: people, writing and pictures that come out right", include_str!("../guides/film-writing.md")),
    ("film-sound", "a film's voices, score, sound cues and mix", include_str!("../guides/film-sound.md")),
    ("film-clips", "making a film's clips, checking them, joining and captions", include_str!("../guides/film-clips.md")),
    ("motion", "an explainer video: motion graphics or a whiteboard, timed to a voice or song", include_str!("../guides/motion.md")),
    ("motion-plan", "the plan of an explainer video", include_str!("../guides/motion-plan.md")),
    ("motion-page", "designing and writing the page of a motion video", include_str!("../guides/motion-page.md")),
    ("board", "whiteboard scenes and their layouts", include_str!("../guides/board.md")),
    ("lesson", "an education film of 3 to 15 minutes that mixes drawings, clips, 3D and footage", include_str!("../guides/lesson.md")),
    ("lab", "an interactive lab that teaches one idea by play", include_str!("../guides/lab.md")),
    ("lab-design", "a lab's question, surprise, acts and challenge", include_str!("../guides/lab-design.md")),
    ("lab-media", "a lab's or game's art, pixel art, 3D, sound, voice and film", include_str!("../guides/lab-media.md")),
    ("game", "a 3D browser game about a real event or skill", include_str!("../guides/game.md")),
    ("game-look", "a game's facts, photos, rights, look, sound and checks", include_str!("../guides/game-look.md")),
    ("scene", "a 3D shot for a film, drawn with three.js", include_str!("../guides/scene.md")),
    ("model-script", "a 3D model for a game, lab or film, made in Godot or Blender: choosing, installing, checking", include_str!("../guides/model-script.md")),
    ("model-godot", "the script for a model in Godot", include_str!("../guides/model-godot.md")),
    ("model-blender", "the script for a model in Blender", include_str!("../guides/model-blender.md")),
    ("model", "a 3D model of a real thing, measured from a video or photos", include_str!("../guides/model.md")),
    ("library", "finished models, textures and sounds to use again; read before making a 3D model", include_str!("../guides/library.md")),
    ("work", "sending a film, lab, game or idea to EonMakers", include_str!("../guides/work.md")),
    ("link", "a link from EonMakers.com: a new project, a build request or a Cloud Agent project", include_str!("../guides/link.md")),
    ("cut", "letting the user delete parts of a video by hand", include_str!("../guides/cut.md")),
];

pub fn run(topic: Option<&str>) -> Result<()> {
    let Some(topic) = topic else {
        println!("Read one with: eon guide TOPIC\n");
        for (name, when, _) in GUIDES {
            println!("{name}: {when}");
        }
        return Ok(());
    };
    let (_, _, text) = GUIDES.iter().find(|(name, ..)| *name == topic).ok_or_else(|| {
        let names: Vec<_> = GUIDES.iter().map(|g| g.0).collect();
        format!("no guide called {topic}. There are: {}", names.join(", "))
    })?;
    print!("{text}");
    Ok(())
}
