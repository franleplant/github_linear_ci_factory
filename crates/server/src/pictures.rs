//! Takes still pictures from recordings, with the program ffmpeg (MCP-13).
//!
//! A recording can come from anyone who can hand in evidence, so ffmpeg is told as little as
//! possible: it reads one file as the kind it is, cannot open anything else, sees none of the
//! server's settings, and is stopped if it takes long.

use crate::now;
use evidence::pictures::{TAKE, Taken};
use files::store::{Files, Reading};
use kernel::{Engine, Fault};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Longer than all pictures of a recording take.
const HOLD: u64 = 1_200_000;
/// How long one picture may take.
const PATIENCE: Duration = Duration::from_secs(15);
/// Pictures of a longer recording than this stay out, in bytes.
const LARGEST: u64 = 1 << 30;

pub struct Camera {
    program: Option<PathBuf>,
}
impl Camera {
    /// With the program at this place, or no pictures if it is `off`. `ffmpeg` if left out.
    pub fn new(program: Option<&str>) -> Self {
        Camera { program: Some(program.unwrap_or("ffmpeg")).filter(|p| *p != "off").map(Into::into) }
    }

    /// Takes the pictures of the next recording. False if there is none.
    pub fn work(&self, engine: &Engine, realm: &str) -> Result<bool, Fault> {
        let Some(wish) = engine.take_effect(realm, TAKE, "server", HOLD, now())? else { return Ok(false) };
        let files = engine.service::<Files>()?;
        let result = match self.take(files, &wish.payload)? {
            Ok(taken) => json!({ "taken": taken }),
            Err(why) => json!({ "problem": why }),
        };
        engine.finish_effect(realm, &wish, result, now())?;
        Ok(true)
    }

    fn take(&self, files: &Files, work: &Value) -> Result<Result<Vec<Taken>, String>, Fault> {
        let Some(program) = &self.program else {
            return Ok(Err("This server takes no pictures from recordings.".into()));
        };
        // Said outright, so that a file cannot pass for a list of other files to open.
        let form = match work["media"].as_str() {
            Some("video/mp4" | "video/quicktime") => "mov",
            Some("video/webm") => "matroska",
            _ => return Ok(Err("Pictures are taken from MP4, QuickTime and WebM only.".into())),
        };
        let hash = work["hash"].as_str().unwrap_or_default();
        let moments: Vec<(u64, u64)> = serde_json::from_value(work["moments"].clone())?;
        let here = Folder::new().map_err(|e| Fault::Broken(format!("no room for pictures: {e}")))?;
        let video = here.0.join("video");
        let contents = files.open(hash)?;
        if contents.size() > LARGEST {
            return Ok(Err("This recording is over 1 GB, so no pictures were taken of it.".into()));
        }
        let copied = std::fs::File::create(&video)
            .and_then(|mut f| std::io::copy(&mut Reading { from: contents, at: 0 }, &mut f));
        copied.map_err(|e| Fault::Broken(format!("a recording could not be read: {e}")))?;
        let picture = here.0.join("picture.jpg");
        let mut taken: Vec<Taken> = Vec::new();
        for (look, at) in moments {
            for at in if look == at { vec![at] } else { vec![look, at] } {
                match one(program, form, at, &here.0, &picture) {
                    Err(why) => return Ok(Err(why)),
                    Ok(None) => {}
                    Ok(Some(bytes)) => {
                        let kept = files.put(&mut bytes.as_slice())?;
                        taken.push(Taken { at, hash: kept.hash, media: kept.media, size: kept.size });
                        break;
                    }
                }
            }
        }
        if taken.is_empty() {
            return Ok(Err("No picture could be taken from this recording. It may be damaged.".into()));
        }
        Ok(Ok(taken))
    }
}

/// The picture at one moment, if the video has one there.
fn one(program: &Path, form: &str, at: u64, folder: &Path, to: &Path) -> Result<Option<Vec<u8>>, String> {
    let _ = std::fs::remove_file(to);
    let at = format!("{}.{:03}", at / 1000, at % 1000);
    let mut c = Command::new(program);
    c.args(["-nostdin", "-v", "error", "-y", "-max_alloc", "500000000", "-threads", "1"])
        .args(["-protocol_whitelist", "file", "-max_pixels", "40000000", "-f", form, "-ss", &at, "-i", "video"])
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf", "scale=w='min(1280,iw)':h=-2"])
        .args(["-c:v", "mjpeg", "-pix_fmt", "yuvj420p", "-q:v", "5", "-f", "image2", "-update", "1", "picture.jpg"])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Found before its settings are taken away.
    c.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        c.env("PATH", path);
    }
    let missing = |e| format!("This server could not start ffmpeg, which takes the pictures: {e}");
    let mut running = c.spawn().map_err(missing)?;
    let until = Instant::now() + PATIENCE;
    loop {
        match running.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            // A video that is made to take forever, or a machine with too much to do.
            _ => {
                let _ = running.kill();
                let _ = running.wait();
                return Err(
                    "Taking pictures from this recording took too long. A shorter recording works better.".into()
                );
            }
        }
    }
    Ok(std::fs::read(to).ok().filter(|b| !b.is_empty()))
}

/// A folder that is gone when the work is done.
struct Folder(PathBuf);
impl Folder {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let at = std::env::temp_dir().join(format!("plumbline-pictures-{}-{n}", std::process::id()));
        std::fs::create_dir(&at)?;
        Ok(Folder(at))
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
