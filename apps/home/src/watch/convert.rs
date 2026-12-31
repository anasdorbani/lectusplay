//! Sound that no browser plays (AC-3, DTS and the like) becomes AAC with ffmpeg, when it is there. The picture stays as it is, so this is little work even for a small server.
//! ffmpeg gets a film from Home itself, and a channel through its input: it never sees an address or a login, and may open nothing else.

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// So many at the same time in the whole home.
const MOST: usize = 12;
static NOW: AtomicUsize = AtomicUsize::new(0);

/// What browsers play by themselves. MP2 and MP3 look the same in a channel, and MP2 they do not know.
pub fn plays(codec: &str) -> bool {
    matches!(codec, "aac" | "mp3" | "opus" | "vorbis" | "flac" | "pcm" | "")
}

/// The program: named by hand, beside this one, or wherever programs are.
pub fn there() -> Option<&'static PathBuf> {
    static AT: OnceLock<Option<PathBuf>> = OnceLock::new();
    AT.get_or_init(|| {
        let name = format!("ffmpeg{}", std::env::consts::EXE_SUFFIX);
        let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(&name)));
        let paths = std::env::var_os("PATH").unwrap_or_default();
        let mut all = std::env::var_os("HOME_FFMPEG").map(PathBuf::from).into_iter().chain(beside).chain(std::env::split_paths(&paths).map(|p| p.join(&name)));
        all.find(|p| p.is_file() && command(p).arg("-version").stdout(Stdio::null()).status().is_ok_and(|s| s.success()))
    })
    .as_ref()
}

fn command(p: &PathBuf) -> Command {
    let mut c = Command::new(p);
    c.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no window
    c
}

/// Where the film comes from.
pub enum From<'a> {
    /// An address of Home itself, and where to begin, in seconds.
    Home(String, f64),
    /// What comes in, beginning with what was read already.
    Here(Vec<u8>, Box<dyn Read + Send + 'a>),
}

/// It ends when this is let go of, or when somebody else ends it.
#[derive(Clone, Default)]
pub struct Work(Arc<Mutex<(Option<Child>, bool)>>);
impl Work {
    pub fn stop(&self) {
        let mut w = self.0.lock().unwrap_or_else(|e| e.into_inner());
        w.1 = true;
        if let Some(c) = &mut w.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
        w.0 = None;
    }
}

/// Those that are at it: whose, of which ticket, and the number of the request.
#[derive(Default)]
pub struct Works(Vec<(String, String, u64, Work)>);
impl Works {
    /// The way for one more. A film has one at a time, a browser four (it may have several tabs), and then the oldest ends.
    /// None when a later request for this film is here already: two that were sent right after each other may arrive the other way round.
    pub fn one(&mut self, device: &str, ticket: &str, turn: u64) -> Option<Work> {
        self.0.retain(|(.., w)| !w.0.lock().unwrap_or_else(|e| e.into_inner()).1);
        if self.0.iter().any(|(_, t, n, _)| t == ticket && *n > turn) {
            return None;
        }
        let of_it = |l: &Self| l.0.iter().filter(|(d, ..)| d == device).count();
        while let Some(at) = self.0.iter().position(|(_, t, ..)| t == ticket).or_else(|| if of_it(self) >= 4 { self.0.iter().position(|(d, ..)| d == device) } else { None }) {
            self.0.remove(at).3.stop();
        }
        let new = Work::default();
        self.0.push((device.into(), ticket.into(), turn, new.clone()));
        Some(new)
    }
    pub fn gone(&mut self, device: &str) {
        self.0.iter().filter(|x| x.0 == device).for_each(|x| x.3.stop());
    }
}

struct Counted;
impl Drop for Counted {
    fn drop(&mut self) {
        NOW.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Sends it until one of them leaves. `Ok(false)`: there was nothing to send, and nothing was said to the browser.
pub fn run(s: &mut TcpStream, from: From, sound: usize, hevc: bool, work: &Work, head: &str) -> io::Result<bool> {
    let Some(p) = there() else { return Ok(false) };
    let counted = Counted;
    if NOW.fetch_add(1, Ordering::SeqCst) >= MOST {
        return Ok(false);
    }
    let live = matches!(from, From::Here(..));
    let mut c = command(p);
    let mut arg = |l: &[&str]| {
        c.args(l.iter().map(OsString::from));
    };
    arg(&["-hide_banner", "-nostdin", "-loglevel", "quiet", "-protocol_whitelist", if live { "pipe" } else { "http,tcp" }]);
    // No playlists of any kind: they could name other addresses.
    arg(&["-format_whitelist", if live { "mpegts" } else { "matroska,webm,mov,mp4,mpegts,avi,flv,asf,mpeg,ogg" }]);
    match &from {
        From::Home(url, at) => {
            if *at > 0. {
                arg(&["-noaccurate_seek", "-ss", &format!("{at:.3}")]);
            }
            // The times stay those of the film, so the browser knows where it is.
            arg(&["-copyts", "-start_at_zero", "-i", url]);
        }
        // What it has is known already (inside.rs), so ffmpeg does not wait long to see it: a channel begins two seconds sooner.
        From::Here(..) => arg(&["-fflags", "+nobuffer+genpts", "-probesize", "2000000", "-analyzeduration", "700000", "-fpsprobesize", "0", "-f", "mpegts", "-i", "pipe:0"]),
    }
    arg(&["-map", "0:v:0?", "-map", &format!("0:a:{sound}?"), "-sn", "-dn", "-map_metadata", "-1", "-map_chapters", "-1", "-c:v", "copy", "-c:a", "aac", "-ac", "2", "-b:a", "192k"]);
    if live {
        arg(&["-f", "mpegts", "-muxdelay", "0", "-muxpreload", "0", "-flush_packets", "1", "pipe:1"]);
    } else {
        if hevc {
            arg(&["-tag:v", "hvc1"]);
        }
        arg(&["-avoid_negative_ts", "disabled", "-f", "mp4", "-movflags", "+empty_moov+default_base_moof+frag_discont+delay_moov", "-frag_duration", "500000", "pipe:1"]);
    }
    let mut child = c.stdin(if live { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).spawn()?;
    let (into, mut out) = (child.stdin.take(), child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?);
    {
        let mut w = work.0.lock().unwrap_or_else(|e| e.into_inner());
        if w.1 {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(true);
        }
        w.0 = Some(child);
    }
    struct Ends<'a>(&'a Work);
    impl Drop for Ends<'_> {
        fn drop(&mut self) {
            self.0.stop();
        }
    }
    let r = std::thread::scope(|t| {
        // The child goes before the threads are waited for: that ends the one below, too.
        let _ends = Ends(work);
        if let (From::Here(first, mut rest), Some(mut into)) = (from, into) {
            std::thread::Builder::new().spawn_scoped(t, move || {
                let mut b = vec![0; 64 << 10];
                let mut ok = into.write_all(&first).is_ok();
                while ok {
                    ok = matches!(rest.read(&mut b), Ok(n) if n > 0 && into.write_all(&b[..n]).is_ok());
                }
            })?;
        }
        let mut b = vec![0; 64 << 10];
        let mut n = out.read(&mut b)?;
        if n == 0 {
            return Ok(false);
        }
        // Somebody who pauses for long begins anew at that place.
        s.set_write_timeout(Some(Duration::from_secs(if live { 60 } else { 900 })))?;
        s.write_all(head.as_bytes())?;
        while n > 0 {
            s.write_all(&b[..n])?;
            n = out.read(&mut b)?;
        }
        Ok(true)
    });
    drop(counted);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_last_request_counts() {
        let over = |w: &Work| w.0.lock().unwrap().1;
        let mut l = Works::default();
        let a = l.one("d", "film", 5).unwrap();
        assert!(l.one("d", "film", 4).is_none() && !over(&a));
        let b = l.one("d", "film", 6).unwrap();
        assert!(over(&a) && !over(&b));
        // Other tabs and other browsers go on, up to four of one browser.
        let more: Vec<_> = (0..4).map(|n| l.one("d", &format!("other{n}"), 0).unwrap()).collect();
        let c = l.one("e", "film2", 0).unwrap();
        assert!(over(&b) && !over(&c) && !more.iter().any(over));
        // What is over keeps nobody away.
        more[0].stop();
        assert!(l.one("d", "other0", 0).is_some() && l.0.len() == 5);
    }
}
