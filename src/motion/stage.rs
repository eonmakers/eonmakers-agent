//! Pictures and videos of a page, moment by moment. The page's clock follows the frames, so every run looks the same.
use crate::browser::Page;
use crate::{Result, ffmpeg};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;

pub struct Stage {
    pub file: PathBuf,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// What the page can read as `window.MOTION`.
    pub motion: Value,
}

/// How the frames become a video.
#[derive(Default)]
pub struct Film {
    /// Frames of the whole video.
    pub frames: usize,
    /// Width and height, when not the page's own.
    pub size: Option<(u32, u32)>,
    pub most_bytes: Option<f64>,
    /// Pages that draw side by side. None chooses by the computer.
    pub pages: Option<usize>,
}

impl Stage {
    fn open(&self, scale: u32, look: bool) -> Result<Page> {
        let mut motion = self.motion.clone();
        motion["fps"] = self.fps.into();
        let start = format!("window.MOTION = {motion};");
        let mut scripts = vec![start.as_str(), include_str!("clock.js")];
        if look {
            scripts.push(include_str!("audit.js"));
        }
        Page::open(&self.file, (self.width, self.height), scale, &scripts)
    }

    /// The page at some moments, in order, each with a report of the text on it.
    pub fn stills(&self, times: &[f64], scale: u32) -> Result<Vec<(Vec<u8>, Value)>> {
        let mut page = self.open(scale, true)?;
        let (mut next, mut all) = (0, vec![]);
        for at in times {
            // Play every frame up to it, so that what builds up over time looks as it will in the video.
            let rate = self.fps as f64;
            let until = (at * rate - 1e-6).ceil().max(0.0) as usize;
            page.run(&format!("(async () => {{ for (let i = {next}; i < {until}; i++) await MOTION_CLOCK.frame(i / {rate}); await MOTION_CLOCK.frame({at}); }})()"))?;
            next = until;
            all.push((page.picture()?, page.run("MOTION_LAYOUT_AUDIT()")?));
        }
        page.sound()?;
        Ok(all)
    }

    /// Draw every frame into a video file.
    pub fn film(&self, out: &Path, film: &Film) -> Result<()> {
        self.scenes(&[(0..film.frames, out.into())], film)
    }

    /// Draw some frames, each run of them into a video file of its own.
    pub fn scenes(&self, parts: &[(Range<usize>, PathBuf)], film: &Film) -> Result<()> {
        ffmpeg::need()?;
        let done = self.draw(parts, film);
        if done.is_err() {
            parts.iter().for_each(|(_, out)| drop(std::fs::remove_file(out)));
        }
        done
    }

    fn encoder(&self, frames: usize, out: &Path, film: &Film) -> Result<Child> {
        let arg = |a: &str| OsString::from(a);
        let mut args: Vec<OsString> = ["-v", "error", "-nostdin", "-y", "-f", "image2pipe", "-framerate"].map(arg).into();
        args.extend([self.fps.to_string().into(), arg("-c:v"), arg("png"), arg("-i"), arg("pipe:0")]);
        if let Some((w, h)) = film.size {
            args.extend([arg("-vf"), format!("scale={w}:{h}:flags=lanczos").into()]);
        }
        // Without B-frames, videos can be joined exactly as they are.
        args.extend(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-preset", "medium", "-bf", "0"].map(arg));
        match film.most_bytes {
            // Aim under the limit, and leave room for the sound.
            Some(most) => {
                let rate = ((most * 8.0 * 0.92 * self.fps as f64 / film.frames as f64 / 1000.0) - 200.0).max(200.0) as u64;
                args.extend([arg("-b:v"), format!("{rate}k").into(), arg("-maxrate"), format!("{rate}k").into(), arg("-bufsize"), format!("{}k", rate * 2).into()]);
            }
            None => args.extend([arg("-crf"), arg("18")]),
        }
        args.extend([arg("-t"), format!("{:.5}", frames as f64 / self.fps as f64).into(), arg("-movflags"), arg("+faststart"), out.into()]);
        Command::new(crate::setup::ffmpeg("ffmpeg")).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg: {e}"))
    }

    /// Several pages share the frames, one after another in turn.
    fn draw(&self, parts: &[(Range<usize>, PathBuf)], film: &Film) -> Result<()> {
        let wanted: Vec<usize> = parts.iter().flat_map(|(frames, _)| frames.clone()).collect();
        let cores = thread::available_parallelism().map_or(2, usize::from);
        let pages = film.pages.unwrap_or((cores / 3).clamp(1, 4)).clamp(1, wanted.len().max(1));
        thread::scope(|s| {
            let turns: Vec<Receiver<Result<Vec<u8>>>> = (0..pages).map(|n| {
                let (send, receive) = sync_channel(3);
                let wanted = &wanted;
                s.spawn(move || {
                    let work = self.open(1, false).and_then(|mut page| {
                        let mut next = 0;
                        for i in 0..wanted.last().map_or(0, |l| l + 1) {
                            // Every page plays every frame and pictures its own, so nothing that builds up is lost.
                            page.run(&format!("MOTION_CLOCK.frame({i} / {})", self.fps))?;
                            if wanted[next] != i {
                                continue;
                            }
                            if next % pages == n && send.send(page.picture()).is_err() {
                                return Ok(());
                            }
                            next += 1;
                        }
                        page.sound()
                    });
                    if let Err(e) = work {
                        let _ = send.send(Err(e));
                    }
                });
                receive
            }).collect();
            let mut drawn = 0;
            for (frames, out) in parts {
                let mut encoder = self.encoder(frames.len(), out, film)?;
                let mut to = encoder.stdin.take().ok_or("ffmpeg takes no pictures")?;
                let mut fed = Ok(());
                for _ in frames.clone() {
                    let picture = turns[drawn % pages].recv().map_err(|_| "a page stopped early".to_string())??;
                    fed = to.write_all(&picture).map_err(|e| format!("ffmpeg stopped: {e}"));
                    if fed.is_err() {
                        break;
                    }
                    drawn += 1;
                    if wanted.len() > 600 && drawn.is_multiple_of(480) {
                        eprintln!("{drawn} of {} frames", wanted.len());
                    }
                }
                drop(to);
                let ended = encoder.wait_with_output().map_err(|e| format!("ffmpeg: {e}"))?;
                if !ended.status.success() {
                    return Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&ended.stderr).trim()));
                }
                fed?;
            }
            // An error after its last picture still counts.
            turns.iter().try_for_each(|t| t.recv().map_or(Ok(()), |last| last.map(|_| ())))
        })
    }

    /// A page with nothing to follow but its own clock.
    pub fn plain(file: &Path, (width, height): (u32, u32), fps: u32) -> Stage {
        Stage { file: file.into(), width, height, fps, motion: json!({}) }
    }
}
