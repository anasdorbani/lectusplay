//! `/Audio/<id>/...`: a song or an audiobook as it is when the player takes it, otherwise in pieces while it plays, or made into a file that is kept for a while.

use super::ask::safe;
use super::convert::{Convert, after, held};
use super::play::{self, which};
use super::source::end_of;
use super::{Call, Home, No, Reply, profile};
use lectusplay_library::convert::{Can, File as Takes, Flow, Hls, How, Kind, Plan, Sound, Want, What, decide};
use lectusplay_library::{File, Item};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// So many bytes of songs that were made are kept, and so many are made at a time.
const MOST: u64 = 2 << 30;
const AT_ONCE: usize = 2;
/// So many are made while they are fetched, and so many of them for one device: this song and the next.
const FLOWS: usize = 16;
const EACH: usize = 2;
/// A long book takes a while.
const PATIENCE: Duration = Duration::from_secs(600);

fn sound(c: &Call, id: &str) -> Result<Arc<Item>, No> {
    c.find(id).and_then(|i| if super::item::media(&i) == "Audio" { Ok(i) } else { Err((404, "item").into()) })
}
/// What the question says that the player takes; `pieces`: the end of the pieces it wants.
fn can(c: &Call, f: &File, files: Vec<Takes>, pieces: &str) -> Can {
    let number = |l: &[&str]| l.iter().find_map(|k| c.q.int(k)).filter(|n| *n > 0);
    let codec = f.inside.of(What::Audio).next().map_or(String::new(), |s| s.codec.clone());
    let limit = Sound {
        codec,
        channels: number(&["transcodingaudiochannels", "maxaudiochannels", "audiochannels"]).map_or(0, |n| n.min(8) as u8),
        rate: number(&["maxaudiosamplerate", "maxsamplerate", "audiosamplerate"]).map_or(0, |n| n.min(1 << 30) as u32),
        most: 0,
    };
    let mut codecs = profile::names(c.q.get("audiocodec").unwrap_or("aac"), ',', profile::codec);
    // Everything can be made into this one.
    if !codecs.iter().any(|c| c == "aac") {
        codecs.push("aac".into());
    }
    let hls = Hls { kind: if pieces.eq_ignore_ascii_case("ts") { Kind::Ts } else { Kind::Fmp4 }, video: vec![], sound: codecs };
    Can { files, sound: vec![limit], hls: vec![hls], picks: true, ..Can::default() }
}
fn want(c: &Call) -> Want {
    let most = ["audiobitrate", "maxstreamingbitrate"].iter().filter_map(|k| c.q.int(k)).filter(|n| *n > 0).min();
    Want { most: most.map(|n| n as u64), from: c.q.int("starttimeticks").map_or(0, |t| t.max(0) as u64 / 10_000), ..Want::default() }
}

/// `/Audio/<id>/universal`: the player says what it takes, and gets that.
pub fn universal(c: &Call, id: &str) -> Result<Reply, No> {
    let i = sound(c, id)?;
    let f = &which(&i, id, c.q.get("mediasourceid"))?;
    // "ts|mp3": a file and what may be in it.
    let files = c.q.list("container").into_iter().take(100).map(|l| {
        let (file, codecs) = l.split_once('|').unwrap_or((&l, ""));
        Takes { container: profile::names(file, ',', profile::container), video: vec![], sound: profile::names(codecs, '|', profile::codec) }
    });
    let mut files: Vec<Takes> = files.collect();
    if files.is_empty() {
        files.push(Takes::default());
    }
    let (can, want) = (can(c, f, files, c.q.get("transcodingcontainer").unwrap_or("mp4")), want(c));
    let hls = c.q.get("transcodingprotocol").is_some_and(|p| p.eq_ignore_ascii_case("hls"));
    give(c, &i, f, id, can, want, hls)
}

/// `/Audio/<id>/stream`, `/Audio/<id>/stream.mp3`: as it is, unless the question says which sound it wants. What is made is always AAC in an mp4.
pub fn stream(c: &Call, id: &str, end: &str) -> Result<Reply, No> {
    let i = sound(c, id)?;
    let f = &which(&i, id, c.q.get("mediasourceid"))?;
    let end = if end.is_empty() { c.q.get("container").unwrap_or("") } else { end };
    let says = !end.is_empty() || ["audiocodec", "audiobitrate", "maxstreamingbitrate"].iter().any(|k| c.q.get(k).is_some());
    if c.q.yes("static") == Some(true) || !says {
        return play::stream(c, id);
    }
    let takes = Takes { container: profile::names(end, ',', profile::container), video: vec![], sound: profile::names(c.q.get("audiocodec").unwrap_or(""), ',', profile::codec) };
    give(c, &i, f, id, can(c, f, vec![takes], "mp4"), want(c), false)
}

/// `/Audio/<id>/master.m3u8`: always in pieces.
pub fn list(c: &Call, id: &str) -> Result<Reply, No> {
    let i = sound(c, id)?;
    let f = &which(&i, id, c.q.get("mediasourceid"))?;
    give(c, &i, f, id, can(c, f, vec![], c.q.get("segmentcontainer").unwrap_or("ts")), want(c), true)
}

fn give(c: &Call, i: &Item, f: &File, id: &str, can: Can, want: Want, hls: bool) -> Result<Reply, No> {
    let v = c.stock.convert().ok().filter(|v| v.all.tools().is_some() && f.inside.ms > 0);
    // Without ffmpeg it is as it is: many players take more than they say.
    let Some(v) = v else { return play::stream(c, id) };
    // One file has no pieces to choose from, so it is always the sound that everything plays.
    let mut can = can;
    if !hls {
        can.hls = vec![Hls { kind: Kind::Fmp4, video: vec![], sound: vec!["aac".into()] }];
    }
    let plan = decide(&f.inside, &can, &want, &v.all.settings());
    if plan.how == How::AsItIs {
        return play::stream(c, id);
    }
    if !hls {
        let path = c.x.shelf.path(i, f).filter(|p| p.is_file()).ok_or((404, "file"))?;
        if want.from > 0 {
            return Ok(Reply::Flow(if c.a.method == "HEAD" { None } else { Some(Flowing::begin(v, &c.me.device, f, &path, &plan, want.from)?) }));
        }
        return Ok(Reply::File { path: made(v, f, &path, &plan)?, sort: "audio/mp4".into(), more: "Cache-Control: no-store\r\n".into(), tag: None });
    }
    // The same player with the same song is the same session, however often it asks for the list.
    let session = c.q.get("playsessionid").map_or_else(|| crate::keep::hex(&crate::keep::random::<16>()), String::from);
    let key = super::named("sound", &format!("{} {} {session}", c.me.device, f.id));
    v.remember(&c.me.device, &i.id, &f.id, &key, vec![(plan, want)]);
    let s = v.run(c, i, &key, |r| r.session(0, true))?;
    s.touch();
    let at = format!("../../Videos/{}/hls/{key}/", i.id);
    let text = s.master_with(&after(c)).lines().map(|l| if l.is_empty() || l.starts_with('#') { format!("{l}\n") } else { format!("{at}{l}\n") }).collect();
    Ok(Reply::Text { sort: super::convert::LIST, text })
}

/// Made while it is fetched, from somewhere in the middle.
pub struct Flowing {
    v: Arc<Convert>,
    from: Flow,
    number: u64,
}
impl Drop for Flowing {
    fn drop(&mut self) {
        held(&self.v.flows).retain(|f| f.1 != self.number);
    }
}
impl Flowing {
    fn begin(v: &Arc<Convert>, device: &str, f: &File, path: &Path, plan: &Plan, ms: u64) -> Result<Flowing, No> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        {
            let mut l = held(&v.flows);
            // Whoever jumps does not always hang up first: the oldest one of the device ends.
            if l.iter().filter(|f| f.0 == device).count() >= EACH
                && let Some(n) = l.iter().position(|f| f.0 == device)
            {
                l.remove(n);
            }
            if l.len() >= FLOWS {
                return Err((503, "busy").into());
            }
            l.push((device.into(), number));
        }
        match v.all.flow(path, &f.inside, plan, ms) {
            Ok(from) => Ok(Flowing { v: v.clone(), from, number }),
            Err(w) => {
                held(&v.flows).retain(|f| f.1 != number);
                Err(No::Said(503, w))
            }
        }
    }
    fn goes(&self) -> bool {
        held(&self.v.flows).iter().any(|f| f.1 == self.number)
    }
}
/// Without ranges, as each place is asked for with `startTimeTicks`.
pub fn pour(s: &mut TcpStream, home: &Home, f: Option<Flowing>, goes: &mut dyn FnMut() -> bool) -> io::Result<()> {
    s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mp4\r\nCache-Control: no-store\r\nAccept-Ranges: none\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n")?;
    let Some(mut f) = f else { return Ok(()) };
    // Looks up now and then, also while a paused player reads nothing.
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    let (mut b, end) = (vec![0; 64 << 10], Duration::from_secs(4 * 3600));
    loop {
        let n = f.from.read(&mut b)?;
        if n == 0 {
            return Ok(());
        }
        let (mut at, since) = (0, Instant::now());
        while at < n {
            match s.write(&b[at..n]) {
                Ok(0) => return Ok(()),
                Ok(m) => at += m,
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) && since.elapsed() < end => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
            if home.keep.all().over || !f.goes() || !goes() {
                return Ok(());
            }
        }
    }
}

/// The address of a file for a player that takes no pieces.
pub fn address(i: &Item, f: &File, want: &Want, token: &str) -> String {
    let most = want.most.map_or(String::new(), |m| format!("&AudioBitRate={m}"));
    let from = if want.from > 0 { format!("&StartTimeTicks={}", want.from * 10_000) } else { String::new() };
    format!("/Audio/{}/stream.m4a?MediaSourceId={}&AudioCodec=aac{most}{from}&ApiKey={}", i.id, f.id, safe(token))
}

/// A whole song, made once and kept beside the pieces.
pub fn made(v: &Convert, f: &File, source: &Path, plan: &Plan) -> Result<PathBuf, No> {
    let name = super::named("sound", &format!("{} {} {:?}", f.id, f.changed, plan.sound));
    let to = v.sounds.join(format!("{name}.m4a"));
    struct On<'a>(&'a Convert, &'a str);
    impl Drop for On<'_> {
        fn drop(&mut self) {
            held(&self.0.making).retain(|k| k != self.1);
            self.0.bell.notify_all();
        }
    }
    let end = Instant::now() + PATIENCE;
    let mut l = held(&v.making);
    while !to.is_file() && (l.len() >= AT_ONCE || l.contains(&name)) {
        if Instant::now() > end {
            return Err((503, "busy").into());
        }
        l = v.bell.wait_timeout(l, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner()).0;
    }
    if to.is_file() {
        return Ok(to);
    }
    l.push(name.clone());
    drop(l);
    let _on = On(v, &name);
    std::fs::create_dir_all(&v.sounds).map_err(|_| (500, "disk"))?;
    room(&v.sounds);
    v.all.whole(source, &f.inside, plan, &to, &|_| {}, &|| false).map_err(|w| No::Said(503, w))?;
    Ok(to)
}
/// Takes the oldest away until there is room.
fn room(dir: &Path) {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| end_of(&e.file_name().to_string_lossy()) == "m4a");
    let mut l: Vec<_> = all.filter_map(|e| e.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), e.path())))).collect();
    l.sort();
    let mut size: u64 = l.iter().map(|x| x.1).sum();
    for (_, n, p) in l {
        if size < MOST {
            break;
        }
        let _ = std::fs::remove_file(p);
        size -= n;
    }
}
