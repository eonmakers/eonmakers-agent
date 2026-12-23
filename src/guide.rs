//! The guides, built into the program so that they always match its commands.
use crate::Result;

/// Name, when to read it, text.
pub const GUIDES: &[(&str, &str, &str)] = &[
    ("media", "making, following and saving media; read first", include_str!("../guides/media.md")),
    ("video", "writing a video prompt with references, speech and sound", include_str!("../guides/video.md")),
    ("screen-text", "signs, screens and other writing seen in a video", include_str!("../guides/screen-text.md")),
    ("speech", "designing a voice and keeping it for a character", include_str!("../guides/speech.md")),
    ("music", "songs and score", include_str!("../guides/music.md")),
    ("sound", "sound effects and ambience", include_str!("../guides/sound.md")),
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
