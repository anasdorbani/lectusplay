//! Runs ffmpeg so that it always ends, and only gets what the rest of the computer leaves over.

use std::ffi::OsString;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Nothing but the file itself is opened, whatever stands in it.
pub const INPUT: [&str; 4] = ["-protocol_whitelist", "file", "-format_whitelist", "mpegts,matroska,webm,mov,mp4,aac"];

pub fn file(p: &Path) -> OsString {
    let mut f = OsString::from("file:");
    f.push(p);
    f
}

pub fn gentle(p: &Path) -> Command {
    let nice = Path::new("/usr/bin/nice");
    let mut c = if cfg!(unix) && nice.is_file() {
        let mut c = Command::new(nice);
        c.args(["-n", "19"]).arg(p);
        c
    } else {
        Command::new(p)
    };
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | 0x4000); // no window, below the others
    c.stdin(Stdio::null()).env("AV_LOG_FORCE_NOCOLOR", "1");
    c
}

/// Gives what it said, of which it keeps the last `most` bytes.
pub fn run(c: &mut Command, limit: Duration, most: usize, cancel: &dyn Fn() -> bool) -> Result<String, String> {
    let mut child = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg does not start: {e}."))?;
    let (tell, told) = mpsc::channel();
    if let Some(mut r) = child.stderr.take() {
        std::thread::spawn(move || {
            let (mut kept, mut b) = (Vec::new(), [0; 8192]);
            while let Ok(n) = r.read(&mut b) {
                if n == 0 {
                    break;
                }
                kept.extend_from_slice(&b[..n]);
                if kept.len() > most * 2 {
                    kept.drain(..kept.len() - most);
                }
            }
            let _ = tell.send(String::from_utf8_lossy(&kept).into_owned());
        });
    }
    let end = Instant::now() + limit;
    let r = loop {
        match child.try_wait() {
            Ok(Some(c)) => break Ok(c.success()),
            Ok(None) if cancel() => break Err("Stopped.".to_string()),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            _ => break Err("It takes too long.".into()),
        }
    };
    if r.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let said = told.recv_timeout(Duration::from_secs(2)).unwrap_or_default();
    if r? { Ok(said) } else { Err(said.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("ffmpeg ended without a word.").chars().take(200).collect()) }
}
