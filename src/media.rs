//! Commands that make media. Defaults and limits belong to the service, so a value is sent only when given.
use crate::Result;
use crate::api::Api;
use crate::picture::{self, Cell};
use crate::{art, config, ffmpeg, flash, job, letter};
use clap::{Args, Subcommand};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Subcommand)]
pub enum Command {
    /// Remote CPU task for an authorized builder or render admin. Members can use local FFmpeg and browser tools.
    Cpu {
        #[arg(value_parser = ["transcode","trim","join","thumbnail","audio","normalize","filmstrip","preview"])]
        operation: String,
        /// Media files, or one browser preview request in JSON
        #[arg(required = true, num_args = 1..=8)]
        files: Vec<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        start: Option<f64>,
        #[arg(long)]
        duration: Option<f64>,
    },
    /// Run a resumable project and collect results in completion order
    #[command(subcommand)]
    Batch(job::batch::Command),
    /// Make a video clip with sound
    Video {
        #[command(flatten)]
        prompt: Prompt,
        /// Seconds
        #[arg(long)]
        duration: Option<f64>,
        /// Picture size, such as 1280x720
        #[arg(long, value_parser = size)]
        size: Option<(u64, u64)>,
        /// A person, place or object to keep the same. Repeat for <Picture 2>, <Picture 3>…
        #[arg(long)]
        image: Vec<PathBuf>,
        /// A voice or sound to follow. Repeat for <Audio 2>…
        #[arg(long)]
        audio: Vec<PathBuf>,
        /// A clip whose motion to follow, <Video 1>
        #[arg(long)]
        video: Option<PathBuf>,
        /// The clip opens on a frame like this picture
        #[arg(long)]
        first_frame: Option<PathBuf>,
        /// The clip ends on a frame like this picture
        #[arg(long)]
        last_frame: Option<PathBuf>,
        /// Sharpen faces shorter than this many pixels
        #[arg(long, value_name = "PIXELS")]
        sharpen_faces_below: Option<u64>,
        /// The clip's exact sound, as long as the clip. The picture follows it
        #[arg(long, conflicts_with = "audio")]
        soundtrack: Option<PathBuf>,
        /// The clip holds small words to be read, such as a sign. Slower
        #[arg(long)]
        readable_text: bool,
        #[command(flatten)]
        run: Run,
    },
    /// Use the image API directly (default FLUX). For local tool selection read eon guide image
    Image {
        #[command(flatten)]
        prompt: Prompt,
        /// A picture to edit or to take from. Repeat for image 2, image 3 and image 4
        #[arg(long)]
        image: Vec<PathBuf>,
        /// Picture size, such as 1280x720
        #[arg(long, value_parser = size)]
        size: Option<(u64, u64)>,
        #[command(flatten)]
        run: Run,
    },
    /// Speak a line, in a voice you describe or a voice you supply
    Speech {
        #[command(flatten)]
        text: Text,
        #[command(flatten)]
        voice: Voice,
        /// The words spoken in the --voice recording
        #[arg(long, requires = "voice")]
        voice_text: Option<String>,
        #[arg(long, requires = "voice", conflicts_with = "voice_text")]
        voice_text_file: Option<PathBuf>,
        /// Language of the text, such as English
        #[arg(long)]
        language: Option<String>,
        /// Longest speech to make, in seconds
        #[arg(long)]
        max_duration: Option<f64>,
        /// A recording whose feeling to follow, with --voice. Any speaker will do
        #[arg(long, requires = "voice", conflicts_with_all = ["voice_text", "voice_text_file", "max_duration"])]
        feeling: Option<PathBuf>,
        /// How closely to follow the feeling, from 0 to 1
        #[arg(long, requires = "feeling")]
        feeling_strength: Option<f64>,
        #[command(flatten)]
        run: Run,
    },
    /// Make music or a song
    Music {
        #[command(flatten)]
        prompt: Prompt,
        #[command(flatten)]
        lyrics: Lyrics,
        /// Longest music to make, in seconds
        #[arg(long)]
        max_duration: Option<f64>,
        #[command(flatten)]
        run: Run,
    },
    /// Make a sound effect or ambience
    Sound {
        #[command(flatten)]
        prompt: Prompt,
        /// What to keep out. Replaces the usual list
        #[arg(long)]
        exclude: Option<String>,
        /// Seconds
        #[arg(long)]
        duration: Option<f64>,
        #[command(flatten)]
        run: Run,
    },
    /// Render a motion scene file using the media service
    Motion { scene: PathBuf, #[command(flatten)] run: Run },
    /// Build a packed Blender scene from a reviewed shot and timing JSON
    Build { request: PathBuf, #[arg(long)] key: String },
    /// Use any model by name. `eon media models MODEL` lists its inputs
    Run {
        path: String,
        /// An input, as name=value
        #[arg(long = "set", value_name = "NAME=VALUE")]
        set: Vec<String>,
        /// A file input, as name=path. Repeat for several files
        #[arg(long = "file", value_name = "NAME=PATH")]
        file: Vec<String>,
        #[command(flatten)]
        run: Run,
    },
    /// Look at a video: put frames of it on one sheet
    Frames(Frames),
    /// Put words on a blank, glowing screen in a video, following it as the camera moves
    Letter(letter::Letter),
    /// Check a video for flashing light that can cause seizures
    Flash { video: PathBuf },
    /// Cut a sheet of icons into clear pictures
    Icons(art::Icons),
    /// Remove a green background
    Cutout(art::Cutout),
    /// Turn drawings on a green background into pixel art
    Sprites(art::Sprites),
    /// List the models, or one model's inputs and limits
    Models { model: Option<String> },
    /// See how requests are going, without waiting
    Status { out: Vec<PathBuf> },
    /// Wait for requests and save their results
    Fetch {
        #[arg(required = true)]
        out: Vec<PathBuf>,
        /// Minutes to wait for each, not counting time in the queue
        #[arg(long, default_value_t = 120)]
        wait_minutes: u64,
    },
    /// Stop requests
    Cancel {
        #[arg(required = true)]
        out: Vec<PathBuf>,
    },
}

#[derive(Args)]
pub struct Frames {
    video: PathBuf,
    /// The sheet, such as sheet.jpg
    #[arg(long)]
    out: PathBuf,
    /// Start and end of the part to look at, in seconds
    #[arg(long)]
    from: Option<f64>,
    #[arg(long)]
    to: Option<f64>,
    /// These times instead, in seconds, such as 1.5,4,7.25
    #[arg(long, value_delimiter = ',', conflicts_with_all = ["from", "to", "count"])]
    at: Vec<f64>,
    /// Lines at each tenth of the width and height, to read places from
    #[arg(long)]
    grid: bool,
    /// How many frames, spread evenly
    #[arg(long, default_value_t = 16, value_parser = clap::value_parser!(u32).range(1..=100))]
    count: u32,
    #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u32).range(1..=20))]
    columns: u32,
    /// Width of each frame. More shows more detail
    #[arg(long, default_value_t = 384, value_parser = clap::value_parser!(u32).range(32..=4096))]
    width: u32,
}

#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct Prompt {
    #[arg(long)]
    prompt: Option<String>,
    #[arg(long)]
    prompt_file: Option<PathBuf>,
}
#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct Text {
    /// The exact words to say
    #[arg(long)]
    text: Option<String>,
    #[arg(long)]
    text_file: Option<PathBuf>,
}
#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct Lyrics {
    /// The words, or [Instrumental]
    #[arg(long)]
    lyrics: Option<String>,
    #[arg(long)]
    lyrics_file: Option<PathBuf>,
}
#[derive(Args)]
#[group(id = "voice_source", required = true, multiple = false)]
pub struct Voice {
    /// Describe a new voice
    #[arg(long)]
    voice_description: Option<String>,
    #[arg(long)]
    voice_description_file: Option<PathBuf>,
    /// A recording of the voice to use. You need the right to use it
    #[arg(long)]
    voice: Option<PathBuf>,
}

#[derive(Args)]
#[group(id = "run_options")]
pub struct Run {
    /// Where to save, without an ending: lines/line-01 gives lines/line-01.flac
    #[arg(long)]
    out: PathBuf,
    /// The same seed and inputs give a similar result
    #[arg(long)]
    seed: Option<u64>,
    /// Use this model instead of the usual one
    #[arg(long)]
    model: Option<String>,
    /// Return once the request is accepted. `eon media fetch OUT` saves the result
    #[arg(long)]
    no_wait: bool,
    /// Minutes to wait, not counting time in the queue
    #[arg(long, default_value_t = 120)]
    wait_minutes: u64,
    /// Make it again, replacing the earlier request and result
    #[arg(long)]
    replace: bool,
    /// Show the request without sending anything
    #[arg(long)]
    dry_run: bool,
}

fn size(value: &str) -> std::result::Result<(u64, u64), String> {
    value.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or_else(|| "write it as 1280x720".into())
}

/// Text given directly or in a file.
fn words(direct: Option<String>, file: Option<PathBuf>) -> Result<Option<String>> {
    let Some(path) = file else { return Ok(direct) };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(text.trim_start_matches('\u{feff}').trim().to_string()))
}

/// The inputs that were given.
#[derive(Default)]
struct Input(Map<String, Value>);
impl Input {
    fn set(mut self, name: &str, value: Option<impl Into<Value>>) -> Self {
        if let Some(value) = value {
            self.0.insert(name.into(), value.into());
        }
        self
    }
    fn file(self, name: &str, path: Option<PathBuf>) -> Result<Self> {
        let file = path.map(|p| job::file_input(&p)).transpose()?;
        Ok(self.set(name, file))
    }
    fn files(self, name: &str, paths: Vec<PathBuf>) -> Result<Self> {
        let files = paths.iter().map(|p| job::file_input(p)).collect::<Result<Vec<_>>>()?;
        Ok(self.set(name, (!files.is_empty()).then_some(files)))
    }
}

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Video { prompt, duration, size, image, audio, video, first_frame, last_frame, sharpen_faces_below, soundtrack, readable_text, run } => {
            let input = Input::default()
                .set("prompt", words(prompt.prompt, prompt.prompt_file)?)
                .set("duration", duration)
                .set("width", size.map(|s| s.0))
                .set("height", size.map(|s| s.1))
                .files("image_urls", image)?
                .files("audio_urls", audio)?
                .file("video_url", video)?
                .file("first_frame_url", first_frame)?
                .file("last_frame_url", last_frame)?
                .file("soundtrack_url", soundtrack)?
                .set("restore_faces_below", sharpen_faces_below)
                .set("readable_text", readable_text.then_some(true));
            make("ntense/video", input, run)
        }
        Command::Image { prompt, image, size, run } => {
            if std::env::var_os("NTENSE_BUILDER_SOCKET").is_some() {
                return Err("Image generation is available only in the standalone agent.".into());
            }
            // Reject invalid edits before reading or uploading any reference files.
            if image.len() > 4 {
                return Err("Give at most four --image references.".into());
            }
            if let Some((w, h)) = size {
                let side = |n: u64| (256..=2048).contains(&n) && n.is_multiple_of(16);
                if !side(w) || !side(h) || w * h > 2048 * 1024 {
                    return Err("Use sides of 256 to 2048 in steps of 16, up to 2097152 pixels in total.".into());
                }
            }
            let input = Input::default()
                .set("prompt", words(prompt.prompt, prompt.prompt_file)?)
                .files("image_urls", image)?
                .set("width", size.map(|s| s.0))
                .set("height", size.map(|s| s.1));
            make("ntense/image", input, run)
        }
        Command::Speech { text, voice, voice_text, voice_text_file, language, max_duration, feeling, feeling_strength, run } => {
            let model = if feeling.is_some() { "indexteam/indextts-2.5" } else if voice.voice.is_some() { "ntense/speech/voice-clone" } else { "ntense/speech/voice-design" };
            let input = Input::default()
                .set("text", words(text.text, text.text_file)?)
                .set("voice_description", words(voice.voice_description, voice.voice_description_file)?)
                .file("audio_url", voice.voice)?
                .set("reference_text", words(voice_text, voice_text_file)?)
                .set("language", language)
                .set("max_duration", max_duration)
                .file("emotion_audio_url", feeling)?
                .set("emotion_strength", feeling_strength);
            make(model, input, run)
        }
        Command::Music { prompt, lyrics, max_duration, run } => {
            let input = Input::default()
                .set("prompt", words(prompt.prompt, prompt.prompt_file)?)
                .set("lyrics", words(lyrics.lyrics, lyrics.lyrics_file)?)
                .set("max_duration", max_duration);
            make("ntense/music", input, run)
        }
        Command::Sound { prompt, exclude, duration, run } => {
            let input = Input::default()
                .set("prompt", words(prompt.prompt, prompt.prompt_file)?)
                .set("negative_prompt", exclude)
                .set("duration", duration);
            make("ntense/sound", input, run)
        }
        Command::Motion { scene, run } => {
            let data = std::fs::read(scene).map_err(|e|e.to_string())?;
            let input: Map<String, Value> = serde_json::from_slice(&data).map_err(|e|e.to_string())?;
            if run.seed.is_some() || run.model.is_some() {return Err("Motion takes a scene and output options only".into());}
            make("motion/render",Input(input),run)
        }
        Command::Cpu {operation,files,out,start,duration} => {
            use base64::{Engine, engine::general_purpose::STANDARD};
            use std::io::{Read, Write};
            let preview = operation=="preview";
            if (operation=="join" && files.len()<2) || (operation!="join" && files.len()!=1)
                || (preview && (start.is_some() || duration.is_some()))
                || start.is_some_and(|v| !(0.0..=3600.0).contains(&v))
                || duration.is_some_and(|v| !(v>0.0 && v<=120.0)) {
                return Err("Check CPU file count and time range".into());
            }
            if out.exists() { return Err("Choose a new output path".into()); }
            let mut left = if preview { 6 * 1024 * 1024 } else { 32 * 1024 * 1024 };
            let mut encoded = Vec::new();
            let mut request = Value::Null;
            for path in files {
                let file = std::fs::File::open(path).map_err(|e|e.to_string())?;
                let mut data = Vec::new();
                file.take(left+1).read_to_end(&mut data).map_err(|e|e.to_string())?;
                if data.is_empty() || data.len() as u64 > left {return Err("Empty file or CPU upload limit exceeded".into());}
                left -= data.len() as u64;
                if preview {request=serde_json::from_slice(&data).map_err(|e|e.to_string())?;}
                else {encoded.push(STANDARD.encode(data));}
            }
            if !preview {
                request=json!({"op":operation,"files":encoded});
                if let Some(v)=start { request["start"]=json!(v); }
                if let Some(v)=duration { request["duration"]=json!(v); }
            }
            let data=api()?.cpu(preview,&request)?;
            let mut file=std::fs::File::create_new(&out).map_err(|e|e.to_string())?;
            file.write_all(&data).map_err(|e|e.to_string())?;
            println!("{}",out.display());
            Ok(())
        }
        Command::Batch(command) => job::batch::run(command),
        Command::Build { request, key } => {
            let input: Value=serde_json::from_slice(&std::fs::read(request).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            println!("{}",api()?.build_scene(&input,&key)?);
            Ok(())
        }
        Command::Run { path, set, file, run } => {
            let described = api()?.get(&format!("models/{}", path.splitn(3, '/').take(2).collect::<Vec<_>>().join("/")))?;
            make(&path, typed(&path, &described, &set, &file)?, run)
        }
        Command::Frames(frames) => sheet(&frames),
        Command::Letter(letter) => letter::run(&letter),
        Command::Flash { video } => flash::run(&video),
        Command::Icons(o) => art::icons(&o),
        Command::Cutout(o) => art::cutout(&o),
        Command::Sprites(o) => art::sprites(&o),
        Command::Models { model } => models(&api()?, model.as_deref()),
        Command::Status { out } => {
            let api = api()?;
            each(out, |path| job::status(&api, path))
        }
        Command::Fetch { out, wait_minutes } => {
            let api = api()?;
            if out.len() > 1 { return job::batch::collect(&api,out,wait_minutes); }
            each(out, |path| job::fetch(&api, path, Duration::from_secs(wait_minutes * 60), true).map(|file| format!("saved as {}", file.display())))
        }
        Command::Cancel { out } => {
            let api = api()?;
            each(out, |path| job::cancel(&api, path))
        }
    }
}

/// How long a video lasts, in seconds.
pub fn length(video: &Path) -> Result<f64> {
    let args = ["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"].map(std::ffi::OsStr::new);
    let raw = ffmpeg::run("ffprobe", args.into_iter().chain([video.as_os_str()]))?;
    String::from_utf8_lossy(&raw).trim().parse().map_err(|_| format!("{} does not say how long it is", video.display()))
}

fn sheet(o: &Frames) -> Result<()> {
    let mut times = o.at.clone();
    if times.is_empty() {
        let (from, to) = (o.from.unwrap_or(0.0), o.to.map_or_else(|| length(&o.video), Ok)?);
        if from >= to {
            return Err("--from must come before --to".into());
        }
        times = picture::spread(from, to, o.count as usize);
    }
    let cells: Vec<_> = picture::frames(&o.video, &times, o.width as usize & !1)?.into_iter().zip(&times).map(|(mut picture, t)| {
        if o.grid { picture::grid(&mut picture) }
        Ok(Cell { label: format!("{t:.2} s"), picture, other: false })
    }).collect::<Result<_>>()?;
    picture::sheet(&cells, o.columns as usize).save(&o.out)?;
    println!("{}", o.out.display());
    Ok(())
}

fn api() -> Result<Api> {
    config::service().map(Api::new)
}

fn make(model: &str, input: Input, run: Run) -> Result<()> {
    let input = input.set("seed", run.seed).0;
    let model = run.model.as_deref().unwrap_or(model);
    if run.dry_run {
        println!("{}", serde_json::to_string_pretty(&json!({ "model": model, "input": input })).map_err(|e| e.to_string())?);
        return Ok(());
    }
    let api = api()?;
    let (path, _) = job::start(&api, model, input, &run.out, run.replace)?;
    if run.no_wait {
        println!("{}: {}", path.display(), job::status(&api, &path)?);
        return Ok(());
    }
    let file = job::fetch(&api, &path, Duration::from_secs(run.wait_minutes * 60), true)?;
    println!("{}", file.display());
    Ok(())
}

/// Do something with each request. One failure does not stop the others.
fn each(out: Vec<PathBuf>, act: impl Fn(&Path) -> Result<String>) -> Result<()> {
    let mut failed = 0;
    for out in &out {
        let path = job::record_path(out)?;
        match act(&path) {
            Ok(line) => println!("{}: {line}", path.display()),
            Err(error) => {
                eprintln!("eon: {}: {error}", path.display());
                failed += 1;
            }
        }
    }
    if failed == 0 { Ok(()) } else { Err(format!("{failed} of {} did not succeed", out.len())) }
}

/// Give `name=value` inputs the types the model asks for.
fn typed(path: &str, model: &Value, set: &[String], files: &[String]) -> Result<Input> {
    let endpoints = model["endpoints"].as_array().ok_or("the media service did not describe this model")?;
    let mode = path.splitn(3, '/').nth(2);
    let endpoint = endpoints.iter().find(|e| e["path"].as_str().unwrap_or("").splitn(3, '/').nth(2) == mode).ok_or_else(|| {
        let modes: Vec<_> = endpoints.iter().filter_map(|e| e["path"].as_str()).collect();
        format!("use one of: {}", modes.join(", "))
    })?;
    let fields = &endpoint["input"]["properties"];
    let split = |pair: &str| -> Result<(String, String)> {
        let (name, value) = pair.split_once('=').ok_or_else(|| format!("{pair}: write it as name=value"))?;
        if fields[name].is_object() { Ok((name.into(), value.into())) } else { Err(format!("this model has no input called {name}. See: eon media models {path}")) }
    };
    let mut input = Input::default();
    for pair in set {
        let (name, value) = split(pair)?;
        let typed: Value = match fields[&name]["type"].as_str() {
            Some("string") if fields[&name]["format"] != "uri" => value.into(),
            Some("string") if name=="scene_url" && fields[&name]["media"]=="blend" && value.starts_with("https://api.eonmakers.com/v1/files/") => value.into(),
            Some("integer" | "number" | "boolean") => serde_json::from_str(&value).map_err(|_| format!("{name}: {value} is not a number"))?,
            _ => return Err(format!("{name} is a file. Use --file {name}=path")),
        };
        input = input.set(&name, Some(typed));
    }
    for pair in files {
        let (name, value) = split(pair)?;
        let file = job::file_input(Path::new(&value))?;
        match fields[&name]["type"].as_str() {
            Some("array") => input.0.entry(name).or_insert_with(|| json!([])).as_array_mut().ok_or("mixed values")?.push(file),
            _ if fields[&name]["format"] == "uri" => input = input.set(&name, Some(file)),
            _ => return Err(format!("{name} is not a file. Use --set {name}=value")),
        }
    }
    Ok(input)
}

fn models(api: &Api, model: Option<&str>) -> Result<()> {
    let Some(model) = model else {
        for m in api.get("models")?["models"].as_array().into_iter().flatten() {
            let name = m["aliases"][0].as_str().or(m["id"].as_str()).unwrap_or("");
            println!("{name}: {} Now {}.", m["description"].as_str().unwrap_or(""), m["title"].as_str().unwrap_or(""));
        }
        return Ok(());
    };
    let short = model.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
    let found = api.get(&format!("models/{short}"))?;
    println!("{} ({}, version {})", found["title"].as_str().unwrap_or(""), found["id"].as_str().unwrap_or(""), found["version"].as_str().unwrap_or(""));
    for endpoint in found["endpoints"].as_array().into_iter().flatten() {
        println!("\n{}: {}", endpoint["path"].as_str().unwrap_or(""), endpoint["description"].as_str().unwrap_or(""));
        let required = endpoint["input"]["required"].as_array().cloned().unwrap_or_default();
        for (name, field) in endpoint["input"]["properties"].as_object().into_iter().flatten() {
            println!("  {name}: {}", describe(field, required.contains(&json!(name))));
        }
    }
    Ok(())
}

fn describe(field: &Value, required: bool) -> String {
    let media = |f: &Value| f["media"].as_str().map(|m| format!("{m} file"));
    let kind = media(field).or_else(|| media(&field["items"]).map(|m| format!("up to {} {m}s", field["maxItems"])))
        .unwrap_or_else(|| field["type"].as_str().unwrap_or("").to_string());
    let mut parts = vec![kind];
    if required {
        parts.push("required".into());
    }
    match (field["minimum"].as_f64(), field["maximum"].as_f64()) {
        (Some(_), Some(max)) if max > 1e12 => {}
        (Some(min), Some(max)) => parts.push(format!("{min} to {max}")),
        _ => {}
    }
    if let Some(n) = field["multipleOf"].as_f64() {
        parts.push(format!("steps of {n}"));
    }
    if let Some(n) = field["maxLength"].as_u64() {
        parts.push(format!("up to {n} characters"));
    }
    if let Some(list) = field["enum"].as_array() {
        parts.push(format!("one of {}", list.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")));
    }
    if !field["default"].is_null() && field["default"] != "" {
        parts.push(format!("usually {}", field["default"]));
    }
    let text = field["description"].as_str().unwrap_or("");
    format!("{}{}{text}", parts.join(", "), if text.is_empty() { "" } else { ". " })
}
