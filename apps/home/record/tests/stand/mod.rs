//! An invented TV service on this computer, with a clock that tests can move and that may run faster: a list, a guide, channels as an endless .ts and as pieces, what was sent already, few screens, and all that can go wrong. And a box with tuners.
#![allow(dead_code)]

use aes::cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray};
use lectusplay_record::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread::ThreadId;
use std::time::{Duration, Instant, SystemTime};

pub const MIN: i64 = 60_000;
pub const HOUR: i64 = 60 * MIN;
/// Thursday, 31 December 2026, 12:00 UTC.
pub const NOON: i64 = 1_798_718_400_000;
pub const USER: &str = "anna-login";
pub const PASS: &str = "secret-word";
const KEY: [u8; 16] = *b"0123456789abcdef";
/// How long the clip is that every channel sends again and again, in milliseconds, and how long a piece of it.
const CLIP: i64 = 1_200_000;
const PIECE: i64 = 2000;

/// A clock that begins somewhere and runs faster. It waits for the recorder: when the computer is busy and one of its threads was not there to look at it, it stands until that thread looks. So a slow computer makes a test slower and changes nothing in it.
#[derive(Clone)]
pub struct Time(Arc<Mutex<Hands>>);
struct Hands {
    now: f64,
    real: Instant,
    speed: f64,
    /// It does not go past this moment before a test says so.
    stop: i64,
    /// What each thread of the recorder that records saw last, and when.
    seen: HashMap<ThreadId, (f64, Instant)>,
}
/// The clock of the computer, which two processes have together.
fn real() -> f64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as f64
}
/// So far it runs without a look, in seconds of the computer; twice what the slowest thread waits by itself.
const STEP: f64 = 0.2;
/// After so long a thread waits for something else than the computer.
const GIVEN_UP: Duration = Duration::from_secs(20);

/// Takes a thread out of the clock when it ends.
struct Left(Vec<Weak<Mutex<Hands>>>);
impl Drop for Left {
    fn drop(&mut self) {
        for h in self.0.iter().filter_map(Weak::upgrade) {
            h.lock().unwrap().seen.remove(&std::thread::current().id());
        }
    }
}
thread_local! {
    static LEFT: RefCell<Left> = const { RefCell::new(Left(vec![])) };
}

impl Hands {
    fn turn(&mut self) -> i64 {
        let (real, most) = (Instant::now(), STEP * 1000. * self.speed);
        let to = self.now + (real - self.real).as_secs_f64() * 1000. * self.speed;
        let to = self.seen.values().filter(|x| real - x.1 < GIVEN_UP).map(|x| x.0 + most).fold(to, f64::min).min(self.stop as f64);
        (self.now, self.real) = (to.max(self.now), real);
        self.now as i64
    }
}
impl Time {
    pub fn new(at: i64, speed: f64) -> Time {
        Time(Arc::new(Mutex::new(Hands { now: at as f64, real: Instant::now(), speed, stop: i64::MAX, seen: HashMap::new() })))
    }
    pub fn now(&self) -> i64 {
        self.0.lock().unwrap().turn()
    }
    pub fn set(&self, at: i64) {
        let mut t = self.0.lock().unwrap();
        (t.now, t.real) = (at as f64, Instant::now());
        t.seen.clear();
    }
    /// Runs to this moment and stands there until [`Time::go`].
    pub fn to(&self, at: i64) {
        self.0.lock().unwrap().stop = at;
        wait("the clock", 60, || self.now() >= at);
    }
    /// The same without waiting for it.
    pub fn not_past(&self, at: i64) {
        self.0.lock().unwrap().stop = at;
    }
    pub fn go(&self) {
        self.not_past(i64::MAX);
    }
    /// Stands as long as this takes.
    pub fn standing<T>(&self, f: impl FnOnce() -> T) -> T {
        let had = {
            let mut t = self.0.lock().unwrap();
            t.turn();
            let now = t.now as i64;
            std::mem::replace(&mut t.stop, now)
        };
        let r = f();
        // What went by meanwhile does not count.
        let mut t = self.0.lock().unwrap();
        t.turn();
        t.stop = had;
        r
    }
    /// For another process, which has a clock of its own then.
    pub fn words(&self) -> String {
        let mut t = self.0.lock().unwrap();
        format!("{} {} {}", t.turn(), real(), t.speed)
    }
    pub fn from_words(s: &str) -> Time {
        let l: Vec<f64> = s.split(' ').map(|x| x.parse().unwrap()).collect();
        Time::new((l[0] + (real() - l[1]) * l[2]) as i64, l[2])
    }
    pub fn clock(&self) -> Clock {
        let t = self.clone();
        Arc::new(move || {
            let me = std::thread::current();
            let mut h = t.0.lock().unwrap();
            let (now, exact) = (h.turn(), h.now);
            if matches!(me.name(), Some("record" | "record-feed")) && h.seen.insert(me.id(), (exact, Instant::now())).is_none() {
                LEFT.with(|l| l.borrow_mut().0.push(Arc::downgrade(&t.0)));
            }
            now
        })
    }
}

/// `seconds` are those of a computer that has nothing else to do; one that has gets ten times as long.
pub fn wait(what: &str, seconds: u64, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed().as_secs() < seconds * 10, "waited too long: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn tools() -> Tools {
    find_tools(Path::new("/nowhere")).expect("ffmpeg is needed for these tests")
}

pub struct Folder(pub PathBuf);
impl Folder {
    pub fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("lectusplay-record-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    /// All files in it, however deep.
    pub fn files(&self) -> Vec<PathBuf> {
        let (mut l, mut todo) = (vec![], vec![self.0.clone()]);
        while let Some(d) = todo.pop() {
            for f in fs::read_dir(d).unwrap().flatten() {
                if f.path().is_dir() { todo.push(f.path()) } else { l.push(f.path()) }
            }
        }
        l.sort();
        l
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Media {
    pub ts: Vec<u8>,
    /// The same in pieces, and once more with another clock.
    pub pieces: [Vec<Vec<u8>>; 2],
}
/// Made once for all tests, and kept in memory.
pub fn media() -> &'static Media {
    static M: OnceLock<Media> = OnceLock::new();
    M.get_or_init(|| {
        let d = Folder::new("clip");
        let at = |n: &str| d.0.join(n).to_string_lossy().into_owned();
        let run = |a: &[&str]| assert!(Command::new(tools().ffmpeg).args(["-loglevel", "error", "-y"]).args(a).status().unwrap().success());
        let long = (CLIP / 1000).to_string();
        run(&[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x90:r=10",
            "-f",
            "lavfi",
            "-i",
            "sine=f=330:r=48000",
            "-t",
            &long,
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "20",
            "-b:v",
            "120k",
            "-maxrate",
            "160k",
            "-bufsize",
            "80k",
            "-c:a",
            "aac",
            "-b:a",
            "32k",
            "-muxrate",
            "400k",
            "-f",
            "mpegts",
            &at("clip.ts"),
        ]);
        let cut = |n: usize, more: &str| {
            run(&[
                "-i",
                &at("clip.ts"),
                "-c",
                "copy",
                "-output_ts_offset",
                more,
                "-f",
                "hls",
                "-hls_time",
                "2",
                "-hls_list_size",
                "0",
                "-hls_segment_filename",
                &at(&format!("{n}-%d.ts")),
                &at(&format!("{n}.m3u8")),
            ]);
            (0..).map_while(|i| fs::read(at(&format!("{n}-{i}.ts"))).ok()).collect::<Vec<_>>()
        };
        Media { pieces: [cut(0, "0"), cut(1, "5000")], ts: fs::read(at("clip.ts")).unwrap() }
    })
}

/// How a file plays: seconds, kinds of streams, and the largest step between two pictures.
pub fn look(p: &Path) -> (f64, String, f64) {
    let t = tools();
    let out = |a: &[&str]| String::from_utf8(Command::new(t.ffprobe.as_ref().unwrap()).args(["-v", "error", "-of", "csv=p=0"]).args(a).arg(p).output().unwrap().stdout).unwrap();
    let kinds: Vec<String> = out(&["-show_entries", "stream=codec_name"]).split_whitespace().map(|s| s.trim_matches(',').to_string()).collect();
    let mut l: Vec<f64> = out(&["-select_streams", "v:0", "-show_entries", "packet=pts_time"]).lines().filter_map(|x| x.trim_matches(',').parse().ok()).collect();
    l.sort_by(f64::total_cmp);
    let step = l.windows(2).map(|w| w[1] - w[0]).fold(0., f64::max);
    (l.last().unwrap_or(&0.) - l.first().unwrap_or(&0.), kinds.join(" "), step)
}

/// A programme in the guide. Times in minutes from noon.
#[derive(Clone, Default)]
pub struct Show {
    pub channel: u32,
    pub start: i64,
    pub stop: i64,
    pub title: String,
    pub sub: String,
    pub about: String,
    pub episode: Option<(u32, u32)>,
    pub kind: String,
}
pub fn show(channel: u32, start: i64, long: i64, title: &str) -> Show {
    Show { channel, start: NOON + start * MIN, stop: NOON + (start + long) * MIN, title: title.into(), ..Show::default() }
}

#[derive(Default)]
pub struct Said {
    /// "live 1", "past 1", "guide", "list", with the time.
    pub asked: Vec<(String, i64)>,
}

pub struct Tv {
    pub time: Time,
    pub port: u16,
    /// Another address of the same service.
    pub second: u16,
    pub guide: Mutex<Vec<Show>>,
    pub screens: AtomicU32,
    pub now: AtomicU32,
    /// The most at once that ever were, and how many were sent away.
    pub most: AtomicU32,
    pub refused: AtomicU32,
    /// Until then nobody is let in.
    pub down: AtomicI64,
    /// Counts how often all connections were cut.
    pub cuts: AtomicU64,
    /// These ports do not answer.
    pub off: Mutex<HashSet<u16>>,
    /// Sends nothing, but stays.
    pub mute: AtomicBool,
    /// Never sends the .ts, only pieces.
    pub only_pieces: AtomicBool,
    /// What was sent already breaks after so many bytes, once.
    pub cut_past: AtomicU64,
    /// Sends what was sent already only in small bites.
    pub slow_past: AtomicBool,
    pub said: Mutex<Said>,
    pub over: AtomicBool,
}

impl Tv {
    pub fn new(time: &Time, screens: u32, guide: Vec<Show>) -> Arc<Tv> {
        media();
        let (a, b) = (TcpListener::bind("127.0.0.1:0").unwrap(), TcpListener::bind("127.0.0.1:0").unwrap());
        let tv = Arc::new(Tv {
            time: time.clone(),
            port: a.local_addr().unwrap().port(),
            second: b.local_addr().unwrap().port(),
            guide: Mutex::new(guide),
            screens: AtomicU32::new(screens),
            now: AtomicU32::new(0),
            most: AtomicU32::new(0),
            refused: AtomicU32::new(0),
            down: AtomicI64::new(0),
            cuts: AtomicU64::new(0),
            off: Mutex::default(),
            mute: AtomicBool::new(false),
            only_pieces: AtomicBool::new(false),
            cut_past: AtomicU64::new(0),
            slow_past: AtomicBool::new(false),
            said: Mutex::default(),
            over: AtomicBool::new(false),
        });
        for l in [a, b] {
            let me = tv.clone();
            std::thread::spawn(move || {
                let port = l.local_addr().unwrap().port();
                for c in l.incoming().flatten() {
                    if me.over.load(SeqCst) {
                        break;
                    }
                    let me = me.clone();
                    std::thread::spawn(move || drop(me.serve(c, port)));
                }
            });
        }
        tv
    }
    /// The record of the service, as Home has it.
    pub fn record(&self) -> String {
        json!({"type": "xtream", "name": "Atlas TV", "addresses": [format!("http://127.0.0.1:{}", self.port), format!("http://127.0.0.1:{}", self.second)], "user": USER, "pass": PASS, "on": true})
            .to_string()
    }
    pub fn cut(&self, seconds: i64) {
        self.down.store(self.time.now() + seconds * 1000, SeqCst);
        self.cuts.fetch_add(1, SeqCst);
    }
    pub fn asked(&self, what: &str) -> usize {
        self.said.lock().unwrap().asked.iter().filter(|x| x.0 == what).count()
    }

    fn serve(&self, c: TcpStream, port: u16) -> std::io::Result<()> {
        c.set_nodelay(true)?;
        let mut r = BufReader::new(c.try_clone()?);
        let mut line = String::new();
        r.read_line(&mut line)?;
        loop {
            let mut h = String::new();
            if r.read_line(&mut h)? < 3 {
                break;
            }
        }
        if self.off.lock().unwrap().contains(&port) || self.over.load(SeqCst) {
            return Ok(());
        }
        let path = line.split(' ').nth(1).unwrap_or("/").to_string();
        let (at, query) = path.split_once('?').unwrap_or((&path, ""));
        let say = |s: String| self.said.lock().unwrap().asked.push((s, self.time.now()));
        let all = |mut c: &TcpStream, code: u32, kind: &str, b: &[u8]| -> std::io::Result<()> {
            write!(c, "HTTP/1.1 {code} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len())?;
            c.write_all(b)
        };
        let parts: Vec<&str> = at.split('/').skip(1).collect();
        match parts.as_slice() {
            ["player_api.php"] => {
                let of = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).unwrap_or("");
                if of("username") != USER || of("password") != PASS {
                    return all(&c, 200, "application/json", b"{\"user_info\":{\"auth\":0}}");
                }
                let v = match of("action") {
                    "" => {
                        json!({"user_info": {"auth": 1, "status": "Active", "max_connections": self.screens.load(SeqCst).to_string(), "active_cons": "0", "allowed_output_formats": ["ts", "m3u8"]}, "server_info": {"timezone": "UTC", "timestamp_now": self.time.now() / 1000}})
                    }
                    "get_live_categories" => json!([{"category_id": "1", "category_name": "Films"}, {"category_id": "2", "category_name": "Late"}]),
                    "get_live_streams" => {
                        say("list".into());
                        json!((1..=8).map(|n| json!({"num": n, "name": format!("Atlas {n}"), "stream_id": n, "epg_channel_id": format!("atlas{n}.example"), "category_id": if n == 8 { "2" } else { "1" }, "tv_archive": (n <= 2) as u32, "tv_archive_duration": if n <= 2 { 3 } else { 0 }})).collect::<Vec<_>>())
                    }
                    "get_simple_data_table" => {
                        say(format!("near {}", of("stream_id")));
                        json!({"epg_listings": []})
                    }
                    _ => json!([]),
                };
                all(&c, 200, "application/json", v.to_string().as_bytes())
            }
            ["xmltv.php"] => {
                say("guide".into());
                all(&c, 200, "text/xml", self.xmltv().as_bytes())
            }
            ["art.png"] => all(&c, 200, "image/png", b"\x89PNG\r\n\x1a\nnot more than a test"),
            ["key"] => all(&c, 200, "application/octet-stream", &KEY),
            ["live", USER, PASS, n] => {
                let (n, end) = n.split_once('.').unwrap_or((n, ""));
                let n: u32 = n.parse().unwrap_or(0);
                if self.time.now() < self.down.load(SeqCst) {
                    return Ok(());
                }
                if end == "m3u8" {
                    if n < 5 && !self.only_pieces.load(SeqCst) {
                        return all(&c, 404, "text/plain", b"");
                    }
                    say(format!("pieces {n}"));
                    return all(&c, 200, "application/x-mpegurl", self.list(n).as_bytes());
                }
                // Channels from 5 on have only pieces, and lead to them.
                if (5..8).contains(&n) {
                    let mut c = &c;
                    return write!(c, "HTTP/1.1 302 X\r\nLocation: /live/{USER}/{PASS}/{n}.m3u8\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                }
                say(format!("live {n}"));
                self.stream(&c, None)
            }
            ["piece", n, i] => {
                let (n, i): (u32, usize) = (n.parse().unwrap_or(0), i.trim_end_matches(".ts").parse().unwrap_or(0));
                let m = media();
                // From the middle of the clip on it has another clock.
                let l = &m.pieces[(i % (CLIP / PIECE) as usize >= 30 && n == 5) as usize];
                let b = &l[i % l.len()];
                all(&c, 200, "video/mp2t", &if n == 6 { locked(b, i as u64) } else { b.clone() })
            }
            ["timeshift", USER, PASS, minutes, start, n] => {
                say(format!("past {}", n.trim_end_matches(".ts")));
                // "2026-12-31:12-30"
                let d: Vec<i64> = start.split(['-', ':']).filter_map(|x| x.parse().ok()).collect();
                let from = if d.len() == 5 { NOON + ((d[2] - 31) * 24 + d[3] - 12) * HOUR + d[4] * MIN } else { 0 };
                self.stream(&c, Some((from, minutes.parse::<i64>().unwrap_or(1) * MIN)))
            }
            _ => all(&c, 404, "text/plain", b""),
        }
    }

    /// The bytes of the clip up to this time.
    fn place(t: i64) -> u64 {
        (t as u128 * (media().ts.len() / 188) as u128 / CLIP as u128) as u64 * 188
    }

    fn stream(&self, mut c: &TcpStream, past: Option<(i64, i64)>) -> std::io::Result<()> {
        let n = self.now.fetch_add(1, SeqCst) + 1;
        struct Less<'a>(&'a AtomicU32);
        impl Drop for Less<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, SeqCst);
            }
        }
        let _less = Less(&self.now);
        if n > self.screens.load(SeqCst) {
            self.refused.fetch_add(1, SeqCst);
            return write!(c, "HTTP/1.1 403 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        self.most.fetch_max(n, SeqCst);
        write!(c, "HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nConnection: close\r\n\r\n")?;
        c.set_write_timeout(Some(Duration::from_secs(5)))?;
        let (ts, cuts) = (&media().ts, self.cuts.load(SeqCst));
        // As services do, a little of what was sent a moment ago comes first.
        let mut at = Tv::place(past.map_or(self.time.now() - 2000, |p| p.0));
        let end = past.map(|p| Tv::place(p.0 + p.1));
        let mut sent = 0;
        while !self.over.load(SeqCst) && self.cuts.load(SeqCst) == cuts {
            let to = end.map_or_else(|| Tv::place(self.time.now()), |e| e.min(at + 188 * if self.slow_past.load(SeqCst) { 40 } else { 2000 }));
            if self.mute.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            while at < to {
                let i = (at % ts.len() as u64) as usize;
                let n = ((to - at) as usize).min(ts.len() - i).min(188 * 400);
                c.write_all(&ts[i..i + n])?;
                at += n as u64;
                sent += n as u64;
            }
            if past.is_some() && self.cut_past.load(SeqCst) > 0 && sent > self.cut_past.load(SeqCst) {
                self.cut_past.store(0, SeqCst);
                break;
            }
            if end == Some(at) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// What a player gets now: the last twenty seconds.
    fn list(&self, n: u32) -> String {
        let last = self.time.now() / PIECE;
        let first = last - 10;
        let mut o = format!("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:{first}\n");
        if n == 6 {
            o += "#EXT-X-KEY:METHOD=AES-128,URI=\"/key\"\n";
        }
        if n == 7 {
            o += "#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://x\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n";
        }
        for i in first..last {
            if n == 5 && matches!(i % (CLIP / PIECE), 0 | 30) {
                o += "#EXT-X-DISCONTINUITY\n";
            }
            o += &format!("#EXTINF:2.0,\n/piece/{n}/{i}.ts\n");
        }
        o
    }

    fn xmltv(&self) -> String {
        let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
        let t = |t: i64| {
            // Only days close to the last one of 2026.
            let m = (t - NOON).div_euclid(MIN) + 12 * 60;
            let d = m.div_euclid(24 * 60);
            let day = if d <= 0 { format!("202612{:02}", 31 + d) } else { format!("202701{d:02}") };
            format!("{day}{:02}{:02}{:02} +0000", m.rem_euclid(1440) / 60, m.rem_euclid(60), (t - NOON).rem_euclid(MIN) / 1000)
        };
        let mut o = String::from("<?xml version=\"1.0\"?>\n<tv>\n");
        for p in self.guide.lock().unwrap().iter() {
            o += &format!("<programme start=\"{}\" stop=\"{}\" channel=\"atlas{}.example\"><title>{}</title>", t(p.start), t(p.stop), p.channel, x(&p.title));
            if !p.sub.is_empty() {
                o += &format!("<sub-title>{}</sub-title>", x(&p.sub));
            }
            if !p.about.is_empty() {
                o += &format!("<desc>{}</desc>", x(&p.about));
            }
            if !p.kind.is_empty() {
                o += &format!("<category>{}</category>", x(&p.kind));
            }
            if let Some((s, n)) = p.episode {
                o += &format!("<episode-num system=\"xmltv_ns\">{}.{}.</episode-num>", s - 1, n - 1);
            }
            o += &format!("<icon src=\"http://127.0.0.1:{}/art.png\"/></programme>\n", self.port);
        }
        // Something at all times, so that the guide goes over all of them.
        for c in 1..=8 {
            for d in -1..3 {
                o += &format!("<programme start=\"{}\" stop=\"{}\" channel=\"atlas{c}.example\"><title>Pause</title></programme>\n", t(NOON + d * 24 * HOUR), t(NOON + (d + 1) * 24 * HOUR));
            }
        }
        o + "</tv>\n"
    }
}

/// AES-128 as pieces have it, with the number of the piece in front.
fn locked(b: &[u8], seq: u64) -> Vec<u8> {
    let aes = aes::Aes128::new(GenericArray::from_slice(&KEY));
    let pad = 16 - b.len() % 16;
    let mut b = [b, &vec![pad as u8; pad]].concat();
    let mut last = (seq as u128).to_be_bytes();
    for x in b.chunks_mut(16) {
        x.iter_mut().zip(last).for_each(|(a, b)| *a ^= b);
        aes.encrypt_block(GenericArray::from_mut_slice(x));
        last.copy_from_slice(x);
    }
    b
}

/// The rest of Home.
#[derive(Default)]
pub struct House {
    pub services: Mutex<Vec<Service>>,
    pub channels: Mutex<Vec<(String, String)>>,
    pub seen: Mutex<HashSet<String>>,
    pub have: Mutex<Vec<String>>,
    pub watching: AtomicU32,
    pub events: Mutex<Vec<Event>>,
}
#[derive(Clone)]
pub struct Me(pub Arc<House>);
impl Home for Me {
    fn services(&self) -> Vec<Service> {
        self.0.services.lock().unwrap().clone()
    }
    fn channels(&self) -> Vec<(String, String)> {
        self.0.channels.lock().unwrap().clone()
    }
    fn may_record(&self, who: &str) -> bool {
        who != "child"
    }
    fn may_see(&self, who: &str, _: &Airing, group: &str, _: bool) -> bool {
        who != "teen" || group != "2"
    }
    fn seen(&self, r: &Recording) -> bool {
        self.0.seen.lock().unwrap().contains(&r.airing.title)
    }
    fn have(&self, a: &Airing) -> bool {
        self.0.have.lock().unwrap().contains(&format!("{} {:?}", a.title, a.number))
    }
    fn watching(&self, _: &str) -> u32 {
        self.0.watching.load(SeqCst)
    }
    fn told(&self, e: Event) {
        self.0.events.lock().unwrap().push(e);
    }
}

/// A service, a house, and a recorder.
pub struct Case {
    pub r: Option<Recorder>,
    pub tv: Arc<Tv>,
    pub time: Time,
    pub house: Arc<House>,
    pub free: Arc<Free>,
    pub dir: Folder,
}
impl Case {
    pub fn new(name: &str, speed: f64, screens: u32, guide: Vec<Show>) -> Case {
        let time = Time::new(NOON, speed);
        let tv = Tv::new(&time, screens, guide);
        time.set(NOON);
        let house = Arc::new(House::default());
        house.services.lock().unwrap().push(Service { sid: "aa".into(), record: tv.record() });
        let mut c = Case { r: None, tv, time, house, free: Arc::new(Box::new(|_: &Path| Some(1 << 40))), dir: Folder::new(name) };
        c.open();
        c
    }
    pub fn setup(&self) -> Setup {
        let free = self.free.clone();
        Setup { clock: Some(self.time.clock()), free: Some(Box::new(move |p| free(p))), tick: Duration::from_millis(30), ..Setup::new(&self.dir.0, Some(tools())) }
    }
    pub fn open(&mut self) {
        self.r = None;
        self.r = Some(Recorder::open(self.setup(), Box::new(Me(self.house.clone()))).unwrap());
        assert_eq!(self.ask("PUT", "/settings", json!({"before": 0, "after": 0, "zone": "Europe/Paris"})).0, 200);
    }
    pub fn r(&self) -> &Recorder {
        self.r.as_ref().unwrap()
    }
    pub fn by(&self, who: &str, method: &str, path: &str, v: Value) -> (u16, Value) {
        self.r().answer(&By { who: who.into(), admin: who == "1" }, method, &format!("/v1/recordings{path}"), &v)
    }
    pub fn ask(&self, method: &str, path: &str, v: Value) -> (u16, Value) {
        self.by("1", method, path, v)
    }
    /// Wants this recorded, and waits until the plan is made with the guide.
    pub fn want(&self, kind: &str, s: &Show, more: Value) -> Value {
        let mut v = json!({"kind": kind, "sid": "aa", "channel": s.channel.to_string(), "start": s.start, "stop": s.stop, "title": s.title});
        v.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
        self.time.standing(|| {
            let r = self.ask("POST", "", v);
            assert_eq!(r.0, 200, "{}", r.1);
            wait("the guide", 20, || self.tv.asked("guide") > 0);
            std::thread::sleep(Duration::from_millis(150));
            r.1
        })
    }
    pub fn guide(&self, f: impl FnOnce(&mut Vec<Show>)) {
        self.time.standing(|| {
            f(&mut self.tv.guide.lock().unwrap());
            let n = self.tv.asked("guide");
            self.r().look();
            wait("the new guide", 20, || self.tv.asked("guide") > n);
            std::thread::sleep(Duration::from_millis(150));
        });
    }
    pub fn all(&self) -> Vec<Recording> {
        let mut l = self.r().recordings();
        l.sort_by_key(|r| r.airing.start);
        l
    }
    pub fn done(&self, n: usize, seconds: u64) -> Vec<Recording> {
        wait(&format!("{n} recordings, of {:#?}", self.all()), seconds, || self.all().iter().filter(|r| r.state == State::Done).count() >= n);
        self.all()
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        self.r = None;
        self.tv.over.store(true, SeqCst);
        for p in [self.tv.port, self.tv.second] {
            let _ = TcpStream::connect(("127.0.0.1", p));
        }
    }
}

/// A box with two tuners: its pages, and the port on which it hears who looks for it.
pub fn tuner(time: &Time) -> (u16, u16) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let time = time.clone();
    media();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let time = time.clone();
            std::thread::spawn(move || -> std::io::Result<()> {
                let mut r = BufReader::new(c.try_clone()?);
                let mut line = String::new();
                r.read_line(&mut line)?;
                let at = line.split(' ').nth(1).unwrap_or("");
                let mut c = &c;
                let (kind, b) = match at {
                    "/discover.json" => (
                        "application/json",
                        json!({"FriendlyName": "HDHomeRun TEST", "ModelNumber": "HDTC-2US", "DeviceID": "1020304A", "BaseURL": "http://elsewhere.example", "TunerCount": 2}).to_string(),
                    ),
                    "/lineup.json" => (
                        "application/json",
                        json!([{"GuideNumber": "4.1", "GuideName": "Harbour", "HD": 1, "URL": "x"}, {"GuideNumber": "5.1", "GuideName": "Locked", "DRM": 1, "URL": "x"}]).to_string(),
                    ),
                    "/lineup.m3u" => ("audio/x-mpegurl", format!("#EXTM3U\n#EXTINF:-1 tvg-id=\"harbour.example\" tvg-chno=\"4.1\",Harbour\nhttp://127.0.0.1:{port}/auto/v4.1\n")),
                    "/auto/v4.1" => {
                        write!(c, "HTTP/1.1 200 OK\r\nContent-Type: video/mpeg\r\nConnection: close\r\n\r\n")?;
                        let mut at = Tv::place(time.now());
                        loop {
                            let to = Tv::place(time.now());
                            while at < to {
                                let i = (at % media().ts.len() as u64) as usize;
                                c.write_all(&media().ts[i..i + 188])?;
                                at += 188;
                            }
                            std::thread::sleep(Duration::from_millis(10));
                        }
                    }
                    _ => ("text/plain", String::new()),
                };
                write!(c, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())
            });
        }
    });
    let u = UdpSocket::bind("127.0.0.1:0").unwrap();
    let heard = u.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut b = [0; 100];
        while let Ok((n, from)) = u.recv_from(&mut b) {
            // The question of the documentation, with its sum.
            assert_eq!(b[..n], [0, 2, 0, 12, 1, 4, 0, 0, 0, 1, 2, 4, 0xff, 0xff, 0xff, 0xff, 0x4e, 0x50, 0x7f, 0x35]);
            let _ = u.send_to(b"something else", from);
            let mut a = vec![0u8, 3, 0, 12, 1, 4, 0, 0, 0, 1, 2, 4, 0x10, 0x20, 0x30, 0x4a];
            let mut s = !0u32;
            for x in &a {
                s ^= *x as u32;
                (0..8).for_each(|_| s = if s & 1 == 1 { s >> 1 ^ 0xedb8_8320 } else { s >> 1 });
            }
            a.extend((!s).to_le_bytes());
            let _ = u.send_to(&a, from);
        }
    });
    (port, heard)
}
