//! A channel in pieces, for a screen that takes nothing but lists of them (a Chromecast): ffmpeg cuts what comes in, with the picture as it is and sound that everything plays.
//! It gets the channel through its input and never sees an address.

use super::convert::{command, there};
use super::held;
use lectusplay_lists::core::Cancel;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// Nobody asked for a piece for this long: the screen has gone.
const GONE: Duration = Duration::from_secs(60);
/// So long the first pieces may take.
const FIRST: Duration = Duration::from_secs(25);
const LIST: &str = "list.m3u8";

pub struct Cut {
    dir: PathBuf,
    child: Mutex<Child>,
    /// Ends the stream of the service.
    cancel: Cancel,
    used: Mutex<Instant>,
    over: AtomicBool,
}

impl Cut {
    /// `dir` is a new folder only for this.
    pub fn begin(dir: PathBuf, mut from: impl Read + Send + 'static, cancel: Cancel) -> io::Result<Arc<Cut>> {
        let mut c = command(there().ok_or(io::ErrorKind::NotFound)?);
        std::fs::create_dir_all(&dir)?;
        c.args(["-hide_banner", "-nostdin", "-loglevel", "quiet", "-protocol_whitelist", "pipe,file", "-format_whitelist", "mpegts"]);
        c.args(["-fflags", "+nobuffer+genpts", "-probesize", "2000000", "-analyzeduration", "700000", "-f", "mpegts", "-i", "pipe:0"]);
        c.args(["-map", "0:v:0?", "-map", "0:a:0?", "-sn", "-dn", "-map_metadata", "-1", "-c:v", "copy", "-c:a", "aac", "-ac", "2", "-b:a", "192k"]);
        // Numbers by the clock: when it has to begin anew they go on, and do not begin again.
        c.args(["-f", "hls", "-hls_time", "3", "-hls_list_size", "8", "-hls_delete_threshold", "4", "-hls_start_number_source", "epoch"]);
        c.args(["-hls_flags", "delete_segments+omit_endlist+temp_file", "-hls_segment_filename"]).arg(dir.join("%d.ts")).arg(dir.join(LIST));
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
        let mut into = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let new = Arc::new(Cut { dir, child: Mutex::new(child), cancel, used: Mutex::new(Instant::now()), over: AtomicBool::new(false) });
        let me = Arc::downgrade(&new);
        std::thread::Builder::new().name("cut".into()).stack_size(512 << 10).spawn(move || {
            let mut b = vec![0; 64 << 10];
            while matches!(from.read(&mut b), Ok(n) if n > 0 && into.write_all(&b[..n]).is_ok()) {}
            if let Some(c) = me.upgrade() {
                c.over.store(true, Ordering::SeqCst);
            }
        })?;
        let me = Arc::downgrade(&new);
        std::thread::Builder::new().name("cut-end".into()).stack_size(128 << 10).spawn(move || watch(me))?;
        Ok(new)
    }

    /// The service has ended it, or nobody was there.
    pub fn over(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }

    /// The list, or one of its pieces. The first list waits until there is something in it.
    pub fn file(&self, name: &str) -> Option<PathBuf> {
        *held(&self.used) = Instant::now();
        let piece = name.strip_suffix(".ts").is_some_and(|n| !n.is_empty() && n.len() < 20 && n.bytes().all(|b| b.is_ascii_digit()));
        let at = self.dir.join(name);
        if piece {
            return Some(at).filter(|p| p.is_file());
        }
        if name != LIST {
            return None;
        }
        let end = Instant::now() + FIRST;
        // A player that begins with one piece stops right after it.
        while pieces(&at) < 2 && Instant::now() < end && !self.over() {
            std::thread::sleep(Duration::from_millis(100));
        }
        Some(at).filter(|p| pieces(p) > 0)
    }

    pub fn stop(&self) {
        self.over.store(true, Ordering::SeqCst);
        self.cancel.cancel();
        let mut c = held(&self.child);
        let _ = c.kill();
        let _ = c.wait();
    }
}
impl Drop for Cut {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn pieces(list: &Path) -> usize {
    std::fs::read_to_string(list).map_or(0, |t| t.lines().filter(|l| l.ends_with(".ts")).count())
}

fn watch(me: Weak<Cut>) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let Some(c) = me.upgrade() else { return };
        if c.over() || held(&c.used).elapsed() > GONE {
            return c.stop();
        }
    }
}
