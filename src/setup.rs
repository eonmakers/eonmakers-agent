//! Finds the programs that eon works with, and installs them for this user only. No password is needed.
use crate::Result;
use clap::{Args, ValueEnum};
use sha2::{Digest, Sha256};
use std::env::consts::{ARCH, OS};
use std::ffi::OsStr;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, fs, io};

#[derive(Args)]
pub struct Options {
    /// The program to install. Without one, list what is here
    tool: Option<Tool>,
    /// Remove the copy that eon installed
    #[arg(long, requires = "tool")]
    remove: bool,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
pub enum Tool {
    Ffmpeg,
    Godot,
    Blender,
}

/// Where a program comes from: its address, size and SHA-256.
type Source = (&'static str, u64, &'static str);

impl Tool {
    pub fn name(self) -> &'static str {
        match self { Tool::Ffmpeg => "ffmpeg", Tool::Godot => "Godot", Tool::Blender => "Blender" }
    }
    pub fn word(self) -> &'static str {
        match self { Tool::Ffmpeg => "ffmpeg", Tool::Godot => "godot", Tool::Blender => "blender" }
    }
    fn purpose(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "video, sound and pictures",
            Tool::Godot => "3D models, small and quick",
            Tool::Blender => "3D models with more detail",
        }
    }
    /// The versions that the guides were tried with.
    fn sources(self) -> Vec<Source> {
        let one = |s: Option<Source>| s.into_iter().collect();
        match self {
            // Built by the ffmpeg-static project, with every codec that eon uses.
            Tool::Ffmpeg => match (OS, ARCH) {
                ("macos", "aarch64") => vec![("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-darwin-arm64.gz", 19246198, "8923876afa8db5585022d7860ec7e589af192f441c56793971276d450ed3bbfa"), ("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-darwin-arm64.gz", 19207077, "d986a8ec7b030899fe66a8a288ed809a3543338705a3ce178cfb85869c5d80be")],
                ("macos", "x86_64") => vec![("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-darwin-x64.gz", 25296431, "929b375c1182d956c51f7ac25e0b2b0411fb01f6f407aa15c9758efeb4242106"), ("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-darwin-x64.gz", 25239438, "d4da574d6e2e197bd259b47d69cf262df9e312af24ad960444f6d806d3d4c186")],
                ("linux", "aarch64") => vec![("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-linux-arm64.gz", 25568691, "754a678672298bc68156adff58aa7385a592c2b30b1d0ae8750c45c915c4bac0"), ("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-linux-arm64.gz", 25493573, "2ab6aba60ee84412dff9188720703376cb4e7aaf7e0b5e43aa8249f2acae5bf8")],
                ("linux", "x86_64") => vec![("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-linux-x64.gz", 29354986, "bfe8a8fc511530457b528c48d77b5737527b504a3797a9bc4866aeca69c2dffa"), ("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-linux-x64.gz", 29276839, "25d9b6ccb05e3d9de9e04e31e2506d8dd7f9f0418981965ac6df12e8d3afd067")],
                // Windows on ARM runs these too.
                ("windows", _) => vec![("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-win32-x64.gz", 29581307, "8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77"), ("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-win32-x64.gz", 29521644, "f309e6223ad89d2fe54bccd420a7709b66fd27540674e92309578ed491a43c8d")],
                _ => vec![],
            },
            Tool::Godot => one(match (OS, ARCH) {
                ("macos", "aarch64") => Some(("https://github.com/godotengine/godot/releases/download/4.8-stable/Godot_v4.8-stable_macos.arm64.zip", 66346009, "dfeed8673bc0795672fd895cec7ec0b0a7fe11185b1bff75cfe9883af6f1868a")),
                ("macos", "x86_64") => Some(("https://github.com/godotengine/godot/releases/download/4.8-stable/Godot_v4.8-stable_macos.x86_64.zip", 73182159, "257f25b6b488a922db01ada7bb417284d77b8655cde27bb7f52a2835db39fdde")),
                ("linux", "aarch64") => Some(("https://github.com/godotengine/godot/releases/download/4.8-stable/Godot_v4.8-stable_linux.arm64.zip", 63653579, "0d9b5588338eec74d190e0b48f2c5667a67dbfc6571be2ef1372a1363fdda8eb")),
                ("linux", "x86_64") => Some(("https://github.com/godotengine/godot/releases/download/4.8-stable/Godot_v4.8-stable_linux.x86_64.zip", 66987858, "df6cc1aa1dab73ae61bfe9607a4cbcd8e9d8312f1c2792bc7234c2c3bb3b8893")),
                ("windows", "x86_64") => Some(("https://github.com/godotengine/godot/releases/download/4.8-stable/Godot_v4.8-stable_win64.exe.zip", 70001334, "a7e86c1dcbf8a1846f5f26c3d35a2bdd222459b5fc74c52f13f4422941e38001")),
                ("windows", "aarch64") => Some(("https://github.com/godotengine/godot/releases/download/4.8-stable/Godot_v4.8-stable_windows_arm64.exe.zip", 70380193, "3fa3b3305fc8b419947a8e08a9cba71dd373ad1787434cc4999577090b633af5")),
                _ => None,
            }),
            Tool::Blender => one(match (OS, ARCH) {
                ("macos", "aarch64") => Some(("https://download.blender.org/release/Blender5.2/blender-5.2.6-macos-arm64.dmg", 346317787, "443a85db32d012141f7420a656f6eea6199a93e29fa32d306de087bb4b48abde")),
                // The last one that was made for Intel Macs.
                ("macos", "x86_64") => Some(("https://download.blender.org/release/Blender4.5/blender-4.5.18-macos-x64.dmg", 339781312, "3a63826aa6611f00cfbd1dd6d5861af3c59559a45a7c233c53777b10924dee35")),
                ("linux", "x86_64") => Some(("https://download.blender.org/release/Blender5.2/blender-5.2.6-linux-x64.tar.xz", 384196244, "cb46b4a3f2cb033e4a1813d024ca5b184bd8738194e5aca8e6d313cd8a4cde4e")),
                ("windows", "x86_64") => Some(("https://download.blender.org/release/Blender5.2/blender-5.2.6-windows-x64.zip", 405737032, "005457c5228eb777adadc3587a8d8eef864cac730b92001f6cffd1918c1f033e")),
                ("windows", "aarch64") => Some(("https://download.blender.org/release/Blender5.2/blender-5.2.6-windows-arm64.zip", 274089715, "8f53dbbbbae93344e283a7e8e083cdcb25f17fead12dd4517810db0ea6de4c11")),
                _ => None,
            }),
        }
    }
    /// What to say when it is not here.
    pub fn missing(self) -> String {
        format!("{} is not installed. Install it with: eon setup {}", self.name(), self.word())
    }

    /// Where it is: the one that is named by hand, the one eon installed, or the user's own.
    pub fn find(self) -> Option<PathBuf> {
        if let Some(chosen) = env::var_os(format!("EON_{}", self.word().to_uppercase())) {
            return Some(chosen.into());
        }
        // The user's own ffmpeg first, because it may be newer. For the others, eon installs one only if theirs is missing or too old.
        let own = folder().ok().map(|f| f.join(self.word()));
        let mut places = vec![];
        if self == Tool::Ffmpeg {
            places.extend(on_path("ffmpeg"));
            places.extend(own.map(|f| f.join(exe("ffmpeg"))));
        } else {
            places.extend(own.and_then(|f| self.inside(&f)));
            let names: &[&str] = if self == Tool::Godot { &["godot", "godot4"] } else { &["blender"] };
            places.extend(names.iter().filter_map(|n| on_path(n)));
            if cfg!(target_os = "macos") {
                places.push(format!("/Applications/{0}.app/Contents/MacOS/{0}", self.name()).into());
            }
            if let (Tool::Blender, Some(root)) = (self, env::var_os("PROGRAMFILES")) {
                let mut versions: Vec<_> = fs::read_dir(Path::new(&root).join("Blender Foundation")).into_iter().flatten().flatten().map(|e| e.path().join("blender.exe")).collect();
                versions.sort();
                places.extend(versions.into_iter().rev());
            }
        }
        places.into_iter().find(|p| p.is_file())
    }
    /// Its version, if the guides need a later one.
    pub fn too_old(self, program: &Path) -> Option<String> {
        let least = match self { Tool::Ffmpeg => return None, Tool::Godot => (4, 4), Tool::Blender => (4, 2) };
        self.version(program).filter(|v| {
            let mut parts = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
            (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) < least
        })
    }
    /// The program inside the folder that eon installed.
    fn inside(self, folder: &Path) -> Option<PathBuf> {
        let here = |p: &Path| p.is_file().then(|| p.to_path_buf());
        if cfg!(target_os = "macos") {
            return here(&folder.join(format!("{0}.app/Contents/MacOS/{0}", self.name())));
        }
        // An archive may hold one folder, and Godot's file is named after its version.
        let files = |f: &Path| fs::read_dir(f).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
        let mut all = files(folder);
        all.extend(all.clone().iter().filter(|p| p.is_dir()).flat_map(|p| files(p)));
        all.sort();
        all.into_iter().filter(|p| p.is_file()).find(|p| {
            let name = p.file_name().and_then(OsStr::to_str).unwrap_or_default();
            match self {
                Tool::Blender => name == exe("blender"),
                _ => name.starts_with("Godot_v") && !name.ends_with("_console.exe") && !name.ends_with(".zip"),
            }
        })
    }
    fn version(self, program: &Path) -> Option<String> {
        let said = Command::new(program).arg(if self == Tool::Ffmpeg { "-version" } else { "--version" }).stdin(Stdio::null()).output().ok().filter(|o| o.status.success())?;
        let text = String::from_utf8_lossy(&said.stdout).into_owned();
        text.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit())).map(|w| w.trim_end_matches(',').to_string())
    }
}

fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}
fn on_path(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?).map(|p| p.join(exe(name))).find(|p| p.is_file())
}
fn folder() -> Result<PathBuf> {
    Ok(env::home_dir().filter(|h| h.is_absolute()).ok_or("your home folder could not be found")?.join(".eon").join("tools"))
}
/// What to start for `ffmpeg` or `ffprobe`: the user's own, or the one that eon installed.
pub fn ffmpeg(name: &str) -> PathBuf {
    on_path(name).or_else(|| Some(folder().ok()?.join("ffmpeg").join(exe(name))).filter(|p| p.is_file())).unwrap_or_else(|| name.into())
}

// ---------------------------------------------------------------- installing

pub fn run(o: Options) -> Result<()> {
    let Some(tool) = o.tool else {
        for tool in [Tool::Ffmpeg, Tool::Godot, Tool::Blender] {
            let size = tool.sources().iter().map(|s| s.1).sum::<u64>() / 1_000_000;
            match tool.find() {
                Some(at) => println!("{}: {}, {}", tool.name(), tool.version(&at).unwrap_or_else(|| "it does not start".into()), at.display()),
                None if size == 0 => println!("{}: not for this computer. {}", tool.name(), instead(tool)),
                None => println!("{}: not installed. For {}. Install it with: eon setup {} ({size} MB to download)", tool.name(), tool.purpose(), tool.word()),
            }
        }
        return Ok(());
    };
    let home = folder()?;
    let own = home.join(tool.word());
    if o.remove {
        if !own.is_dir() {
            return Err(format!("eon has not installed {}, so there is nothing to remove", tool.name()));
        }
        fs::remove_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
        println!("removed {}", own.display());
        return Ok(());
    }
    if let Some(at) = tool.find()
        && let Some(version) = tool.version(&at)
        && tool.too_old(&at).is_none()
    {
        println!("{} {version} is ready: {}", tool.name(), at.display());
        return Ok(());
    }
    let sources = tool.sources();
    if sources.is_empty() {
        return Err(format!("there is no {} for this computer. {}", tool.name(), instead(tool)));
    }
    fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    // Made beside its place and moved there when it is whole.
    let part = Part(home.join(format!(".{}-{}", tool.word(), std::process::id())));
    let _ = fs::remove_dir_all(&part.0);
    fs::create_dir_all(&part.0).map_err(|e| format!("{}: {e}", part.0.display()))?;
    let ready = part.0.join("ready");
    fs::create_dir_all(&ready).map_err(|e| e.to_string())?;
    for source in &sources {
        let file = download(source, &part.0)?;
        unpack(&file, &ready)?;
        let _ = fs::remove_file(file);
    }
    let _ = fs::remove_dir_all(&own);
    fs::rename(&ready, &own).map_err(|e| format!("{}: {e}", own.display()))?;
    let at = if tool == Tool::Ffmpeg { Some(own.join(exe("ffmpeg"))) } else { tool.inside(&own) }.ok_or("the download does not hold the program")?;
    let version = tool.version(&at).ok_or_else(|| format!("{} was installed, but it does not start on this computer: {}", tool.name(), at.display()))?;
    println!("{} {version} is ready: {}", tool.name(), at.display());
    Ok(())
}
fn instead(tool: Tool) -> &'static str {
    if tool == Tool::Blender { "Use Godot: eon setup godot" } else { "Install it from its own website" }
}

struct Part(PathBuf);
impl Drop for Part {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn download((url, size, sum): &Source, into: &Path) -> Result<PathBuf> {
    let name = url.rsplit('/').next().unwrap_or("download");
    let file = into.join(name);
    eprintln!("downloading {name}, {} MB, from {}", size / 1_000_000, url.split('/').nth(2).unwrap_or(url));
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(30))).timeout_recv_response(Some(Duration::from_secs(60))).build().into();
    let mut from = agent.get(*url).call().map_err(|e| format!("{name} could not be downloaded: {e}"))?.into_body().into_reader();
    let mut to = fs::File::create(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let (mut hash, mut done, mut told, mut some) = (Sha256::new(), 0u64, 0, vec![0; 1 << 18]);
    loop {
        let n = from.read(&mut some).map_err(|e| format!("the download of {name} stopped: {e}. Run the command again"))?;
        if n == 0 {
            break;
        }
        hash.update(&some[..n]);
        to.write_all(&some[..n]).map_err(|e| format!("{}: {e}", file.display()))?;
        done += n as u64;
        // Never more than was promised.
        if done > *size {
            break;
        }
        if done * 4 / size > told {
            told = done * 4 / size;
            eprintln!("{}%", told * 25);
        }
    }
    if format!("{:x}", hash.finalize()) != *sum {
        return Err(format!("{name} is not the file that was expected, so it was not installed. Run the command again. If it happens twice, tell the user"));
    }
    Ok(file)
}

fn unpack(file: &Path, into: &Path) -> Result<()> {
    let name = file.file_name().and_then(OsStr::to_str).unwrap_or_default();
    let wrong = |e: io::Error| format!("{name} could not be unpacked: {e}");
    if let Some(name) = name.strip_suffix(".gz") {
        // ffmpeg-darwin-arm64 is kept as ffmpeg.
        let to = into.join(exe(name.split('-').next().unwrap_or(name)));
        let from = fs::File::open(file).map_err(wrong)?;
        io::copy(&mut flate2::read::GzDecoder::new(from), &mut fs::File::create(&to).map_err(wrong)?).map_err(wrong)?;
        return allow(&to, 0o755).map_err(wrong);
    }
    if name.ends_with(".zip") {
        return unzip(file, into).map_err(wrong);
    }
    let tool = |program: &str, args: &[&OsStr]| -> Result<()> {
        let done = Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
        if done.status.success() { Ok(()) } else { Err(format!("{name} could not be unpacked: {}", String::from_utf8_lossy(&done.stderr).trim())) }
    };
    if name.ends_with(".dmg") {
        let disk = into.with_file_name("disk");
        fs::create_dir_all(&disk).map_err(wrong)?;
        tool("hdiutil", &["attach".as_ref(), "-nobrowse".as_ref(), "-readonly".as_ref(), "-mountpoint".as_ref(), disk.as_ref(), file.as_ref()])?;
        let copied = tool("ditto", &[disk.join("Blender.app").as_ref(), into.join("Blender.app").as_ref()]);
        tool("hdiutil", &["detach".as_ref(), disk.as_ref()])?;
        return copied;
    }
    tool("tar", &["-xf".as_ref(), file.as_ref(), "-C".as_ref(), into.as_ref()])
}

#[cfg(unix)]
fn allow(file: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(file, fs::Permissions::from_mode(mode))
}
#[cfg(not(unix))]
fn allow(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

/// Unpack a zip file. Not every computer has a program for it.
fn unzip(file: &Path, into: &Path) -> io::Result<()> {
    let bad = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_string());
    let mut zip = fs::File::open(file)?;
    let size = zip.metadata()?.len();
    // The list of files is at the end, and the last record says where it starts.
    let mut end = vec![0; size.min(66_000) as usize];
    zip.seek(SeekFrom::End(-(end.len() as i64)))?;
    zip.read_exact(&mut end)?;
    let last = end.windows(4).rposition(|w| w == b"PK\x05\x06").filter(|p| p + 22 <= end.len()).ok_or_else(|| bad("it is not a zip file"))?;
    let short = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]) as usize;
    let word = |b: &[u8], at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let (count, length, start) = (short(&end, last + 10), word(&end, last + 12) as u64, word(&end, last + 16) as u64);
    if count == 0xffff || start + length > size {
        return Err(bad("this kind of zip file is not supported"));
    }
    let mut list = vec![0; length as usize];
    zip.seek(SeekFrom::Start(start))?;
    zip.read_exact(&mut list)?;
    let mut at = 0;
    for _ in 0..count {
        let entry = list.get(at..).filter(|e| e.len() >= 46 && e.starts_with(b"PK\x01\x02")).ok_or_else(|| bad("its list is damaged"))?;
        let (method, packed, named, mode, place) = (short(entry, 10), word(entry, 20) as u64, short(entry, 28), word(entry, 38) >> 16, word(entry, 42) as u64);
        let name = String::from_utf8_lossy(entry.get(46..46 + named).ok_or_else(|| bad("its list is damaged"))?).into_owned();
        at += 46 + named + short(entry, 30) + short(entry, 32);
        // Nothing may be written outside the folder.
        if Path::new(&name).components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
            return Err(bad("it holds a file with an unsafe name"));
        }
        let to = into.join(&name);
        if name.ends_with('/') {
            fs::create_dir_all(&to)?;
            continue;
        }
        to.parent().map_or(Ok(()), fs::create_dir_all)?;
        let mut head = [0; 30];
        zip.seek(SeekFrom::Start(place))?;
        zip.read_exact(&mut head)?;
        zip.seek(SeekFrom::Current((short(&head, 26) + short(&head, 28)) as i64))?;
        let raw = (&mut zip).take(packed);
        let mut raw: Box<dyn Read> = match method {
            0 => Box::new(raw),
            8 => Box::new(flate2::read::DeflateDecoder::new(raw)),
            _ => return Err(bad("this kind of zip file is not supported")),
        };
        if mode & 0o170000 == 0o120000 {
            return Err(bad("it holds a link"));
        }
        io::copy(&mut raw, &mut fs::File::create(&to)?)?;
        if mode & 0o111 != 0 {
            allow(&to, 0o755)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip file with one stored file.
    fn zip(name: &str, text: &[u8]) -> Vec<u8> {
        let size = (text.len() as u32).to_le_bytes();
        let named = (name.len() as u16).to_le_bytes();
        let mut out = [b"PK\x03\x04".as_slice(), &[0; 14], &size, &size, &named, &[0; 2], name.as_bytes(), text].concat();
        let start = out.len() as u32;
        out.extend([b"PK\x01\x02".as_slice(), &[0; 16], &size, &size, &named, &[0; 8], &(0o100755u32 << 16).to_le_bytes(), &[0; 4], name.as_bytes()].concat());
        let length = out.len() as u32 - start;
        out.extend([b"PK\x05\x06".as_slice(), &[0; 4], &[1, 0, 1, 0], &length.to_le_bytes(), &start.to_le_bytes(), &[0; 2]].concat());
        out
    }

    #[test]
    fn a_zip_is_unpacked_and_stays_in_its_folder() {
        let place = Part(env::temp_dir().join(format!("eon-zip-{}", std::process::id())));
        let into = place.0.join("in");
        fs::create_dir_all(&into).unwrap();
        let file = place.0.join("a.zip");
        fs::write(&file, zip("app/run", b"hello")).unwrap();
        unzip(&file, &into).unwrap();
        assert_eq!(fs::read(into.join("app/run")).unwrap(), b"hello");
        for name in ["../out", "/out"] {
            fs::write(&file, zip(name, b"bad")).unwrap();
            assert!(unzip(&file, &into).unwrap_err().to_string().contains("unsafe"), "{name}");
        }
        fs::write(&file, b"nothing").unwrap();
        assert!(unzip(&file, &into).is_err());
    }
}
