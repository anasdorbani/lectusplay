//! ffmpeg: where it is, what it can do, and running it so that it always ends. All it makes comes through its output: when Home is gone, that pipe breaks and ffmpeg ends too.

use serde::Serialize;
use std::collections::HashSet;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: Option<PathBuf>,
    /// "7.1.1-Jellyfin"
    pub version: String,
}

const EXE: &str = std::env::consts::EXE_SUFFIX;

/// Named by hand (`HOME_FFMPEG`), beside this program, in `dir` where Home may have put one itself, wherever programs are, or where that of Jellyfin lies.
pub fn find_tools(dir: &Path) -> Option<Tools> {
    let name = format!("ffmpeg{EXE}");
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(&name)));
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let mut all: Vec<PathBuf> = std::env::var_os("HOME_FFMPEG").map(PathBuf::from).into_iter().chain(beside).collect();
    all.push(dir.join(&name));
    all.extend(std::env::split_paths(&paths).map(|p| p.join(&name)));
    all.push(Path::new("/usr/lib/jellyfin-ffmpeg").join(&name));
    // The small one of earlier images only changes sounds. It counts when there is no other.
    let mut small = None;
    for p in all.into_iter().filter(|p| p.is_file()) {
        let Some(t) = look(&p) else { continue };
        if Has::of(&t).encoders.iter().any(|e| e.starts_with("h264_") || e == "libx264") {
            return Some(t);
        }
        small.get_or_insert(t);
    }
    small
}

pub(crate) fn look(p: &Path) -> Option<Tools> {
    let o = run(command(p, false).arg("-version"), Duration::from_secs(10), 1 << 20, &|| false).ok()?;
    let s = String::from_utf8_lossy(&o.out).into_owned();
    let version = s.strip_prefix("ffmpeg version ")?.split_whitespace().next()?.to_string();
    let probe = p.with_file_name(format!("ffprobe{EXE}"));
    let there = probe.is_file() && run(command(&probe, false).arg("-version"), Duration::from_secs(10), 1 << 20, &|| false).is_ok();
    Some(Tools { ffmpeg: p.into(), ffprobe: there.then_some(probe), version })
}

/// What this ffmpeg was built with.
#[derive(Clone, Debug, Default)]
pub(crate) struct Has {
    pub filters: HashSet<String>,
    pub encoders: HashSet<String>,
}
impl Has {
    pub fn of(t: &Tools) -> Has {
        let list = |what: &str| {
            let o = run(command(&t.ffmpeg, false).args(["-hide_banner", what]), Duration::from_secs(10), 1 << 20, &|| false);
            let s = o.map(|o| String::from_utf8_lossy(&o.out).into_owned()).unwrap_or_default();
            s.lines().filter_map(|l| l.split_whitespace().nth(1).map(str::to_string)).collect()
        };
        Has { filters: list("-filters"), encoders: list("-encoders") }
    }
    pub fn filter(&self, f: &str) -> bool {
        self.filters.contains(f)
    }
    pub fn encoder(&self, e: &str) -> bool {
        self.encoders.contains(e)
    }
}

/// `gently`: it only gets what others leave over.
pub(crate) fn command(p: &Path, gently: bool) -> Command {
    #[cfg(unix)]
    let mut c = match Path::new("/usr/bin/nice") {
        n if gently && n.is_file() => {
            let mut c = Command::new(n);
            c.args(["-n", "15"]).arg(p);
            c
        }
        _ => Command::new(p),
    };
    #[cfg(not(unix))]
    let mut c = Command::new(p);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | if gently { 0x4000 } else { 0 }); // no window
    let _ = gently;
    c.stdin(Stdio::null()).env("AV_LOG_FORCE_NOCOLOR", "1");
    c
}

/// ffmpeg with what every call has.
pub(crate) fn ffmpeg(t: &Tools, gently: bool) -> Command {
    let mut c = command(&t.ffmpeg, gently);
    c.args(["-hide_banner", "-nostdin", "-loglevel", "error"]);
    c
}

/// No playlists of any kind: they could name other files and addresses.
const FILES: &str = "matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,mpegts,avi,flv,asf,mpeg,mpegvideo,ogg,rm,nut,wtv,mxf,dv,h264,hevc,m4v,mp3,aac,flac,wav,w64,aiff,ape,wv,tta,tak,ac3,eac3,dts,dtshd,truehd,caf,amr,au,dsf,iff,mpc,mpc8,srt,ass,webvtt,sup,microdvd,subviewer,sami,vobsub,jpeg_pipe,png_pipe";

/// The file to read, and nothing but this file: whatever stands in it opens no other and no address.
pub(crate) fn input(p: &Path) -> Vec<OsString> {
    if let Some(url) = crate::net::net(p) {
        // Home itself, which asks the one place where the film is. A service that hangs up while nobody reads is asked again.
        let l = ["-protocol_whitelist", "http,tcp", "-reconnect", "1", "-reconnect_delay_max", "5", "-format_whitelist", FILES, "-i", url];
        return l.map(OsString::from).into();
    }
    let mut f = OsString::from("file:");
    f.push(p);
    ["-protocol_whitelist".into(), "file,pipe".into(), "-format_whitelist".into(), FILES.into(), "-i".into(), f].into()
}

pub(crate) struct Out {
    pub out: Vec<u8>,
}

/// Ends with whoever holds it.
pub(crate) struct Held(pub Child);
impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(crate) fn begin(c: &mut Command) -> Result<Held, String> {
    c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map(Held).map_err(|e| format!("ffmpeg does not start: {e}."))
}

/// The end of what a program complains, however much that is.
pub(crate) fn complaints(mut r: impl Read + Send + 'static) -> mpsc::Receiver<String> {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut kept, mut b) = (Vec::new(), [0; 4096]);
        while let Ok(n) = r.read(&mut b) {
            if n == 0 {
                break;
            }
            kept.extend_from_slice(&b[..n]);
            if kept.len() > 32 << 10 {
                kept.drain(..kept.len() - (16 << 10));
            }
        }
        let _ = tell.send(String::from_utf8_lossy(&kept).into_owned());
    });
    told
}

/// Runs it to its end and gives what it wrote; it never takes longer than `limit`, and never gives more than `most`.
pub(crate) fn run(c: &mut Command, limit: Duration, most: usize, cancel: &dyn Fn() -> bool) -> Result<Out, String> {
    let mut o = Vec::new();
    pour(c, limit, cancel, &mut |b| {
        if o.len() + b.len() > most {
            return Err("ffmpeg says more than it should.".into());
        }
        o.extend_from_slice(b);
        Ok(())
    })?;
    Ok(Out { out: o })
}

/// The same, with what it writes given on as it comes.
pub(crate) fn pour(c: &mut Command, limit: Duration, cancel: &dyn Fn() -> bool, into: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
    let mut child = begin(c)?;
    let (Some(mut out), Some(err)) = (child.0.stdout.take(), child.0.stderr.take()) else { return Err("ffmpeg does not start.".into()) };
    let err = complaints(err);
    // A thread reads, so that a program that is stuck does not hold this one.
    let (tell, told) = mpsc::sync_channel::<Vec<u8>>(8);
    std::thread::spawn(move || {
        let mut b = vec![0; 256 << 10];
        while let Ok(n) = out.read(&mut b) {
            if n == 0 || tell.send(b[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let end = Instant::now() + limit;
    loop {
        match told.recv_timeout(Duration::from_millis(100)) {
            Ok(b) => into(&b)?,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => {}
        }
        if cancel() {
            return Err("Stopped.".into());
        }
        if Instant::now() > end {
            return Err("It takes too long.".into());
        }
    }
    let code = loop {
        match child.0.try_wait() {
            Ok(Some(c)) => break c,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            _ => return Err("It takes too long.".into()),
        }
    };
    let err = err.recv_timeout(Duration::from_secs(2)).unwrap_or_default();
    if code.success() { Ok(()) } else { Err(said(&err)) }
}

/// The last thing it said, without numbers of memory in it.
pub(crate) fn said(err: &str) -> String {
    let l = err.lines().map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with("Conversion failed") && !l.starts_with("Last message repeated")).unwrap_or("");
    let l = if l.starts_with('[') { l.split_once("] ").map_or(l, |x| x.1) } else { l };
    if l.is_empty() { "ffmpeg ended without a word.".into() } else { l.chars().take(300).collect() }
}
