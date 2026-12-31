//! DLNA: a TV or a speaker that takes an address over SOAP (UPnP AVTransport and RenderingControl) and is asked each second what it does.

use crate::http::Line;
use crate::player::Far;
use crate::plays::{self, Plays};
use crate::screen::*;
use crate::xml::{all, safe, text};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// One of its services: what it calls it, and where it hears.
#[derive(Clone, Debug, PartialEq)]
struct Service {
    kind: String,
    path: String,
    /// What it can do.
    more: String,
}

/// An address in its description, as a path on the same screen. Any other place is not asked.
fn path(at: SocketAddr, page: &str, u: &str) -> Option<String> {
    if u.contains("://") {
        return crate::find::place(u).filter(|p| p.0 == at).map(|p| p.1);
    }
    Some(if u.starts_with('/') { u.into() } else { format!("{}{u}", &page[..page.rfind('/').map_or(0, |i| i + 1)]) }).filter(|p| p.starts_with('/'))
}

fn services(at: SocketAddr, page: &str, x: &str) -> Vec<Service> {
    let base = text(x, "URLBase");
    let base = crate::find::place(&base).filter(|p| p.0 == at).map_or(page.to_string(), |p| p.1);
    let l = all(x, "service")
        .into_iter()
        .filter_map(|s| Some(Service { kind: text(s, "serviceType"), path: path(at, &base, &text(s, "controlURL"))?, more: path(at, &base, &text(s, "SCPDURL")).unwrap_or_default() }));
    l.collect()
}
fn of<'a>(l: &'a [Service], name: &str) -> Option<&'a Service> {
    l.iter().find(|s| s.kind.contains(&format!(":service:{name}:")))
}

/// What answered: a screen, or something else.
pub fn look(at: SocketAddr, page: &str) -> Option<Screen> {
    let mut line = Line::new(at, false);
    line.wait = Duration::from_secs(4);
    let x = line.ask("GET", page, &[], &[]).ok().filter(|a| a.code == 200)?.text();
    let l = services(at, page, &x);
    of(&l, "AVTransport")?;
    let sink = of(&l, "ConnectionManager").and_then(|s| soap(&mut line, s, "GetProtocolInfo", "").ok()).map_or(String::new(), |a| text(&a, "Sink").to_lowercase());
    let sound_only = sink.contains("audio/") && !sink.contains("video/");
    let id = text(&x, "UDN").trim_start_matches("uuid:").to_string();
    let (name, model) = (text(&x, "friendlyName"), text(&x, "modelName"));
    Some(Screen {
        id: if id.is_empty() { at.to_string() } else { id },
        way: Way::Dlna,
        name: if name.is_empty() { model.clone() } else { name },
        maker: text(&x, "manufacturer"),
        model,
        at,
        page: page.into(),
        sound_only,
        apple: false,
    })
}

/// `args` is XML that is safe already. An error of UPnP comes as `Err(Ok(its number))`.
fn soap(line: &mut Line, s: &Service, what: &str, args: &str) -> Result<String, Result<u32, Problem>> {
    let kind = safe(&s.kind);
    let b = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{what} xmlns:u=\"{kind}\">{args}</u:{what}></s:Body></s:Envelope>"
    );
    let head = [("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPAction", &format!("\"{kind}#{what}\""))];
    let a = line.ask("POST", &s.path, &head, b.as_bytes()).map_err(|e| Err(e.into()))?;
    let t = a.text();
    match a.code {
        200 => Ok(t),
        _ => Err(text(&t, "errorCode").parse().map_err(|_| Problem::Strange(format!("Error {}", a.code)))),
    }
}

pub struct Dlna {
    line: Line,
    screen: Screen,
    av: Service,
    sound: Option<Service>,
    /// It takes the next one while this one plays.
    follows: bool,
    loudest: u32,
    sink: String,
    given: Play,
    at: usize,
    /// What it was told to play now, and which one comes after it.
    url: String,
    after: Option<(usize, String)>,
    /// Where a [`Form::Stream`] began, as the screen counts from there.
    base: u64,
    began: bool,
    stopped: u8,
    looked: Option<Instant>,
    turn: u32,
    now: Now,
}

/// "1:02:03.5" in milliseconds.
fn time(s: &str) -> Option<u64> {
    let mut l = s.trim().split(':').rev();
    let sec: f64 = l.next()?.parse().ok().filter(|s: &f64| s.is_finite() && *s >= 0.)?;
    let (m, h): (u64, u64) = (l.next()?.parse().ok()?, l.next()?.parse().ok()?);
    Some((sec * 1000.) as u64 + m.min(6000) * 60_000 + h.min(10_000) * 3_600_000)
}
fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// What the screen is told about an item, in the XML it wants (DIDL-Lite).
fn about(i: &Item, mime: &str, words: Option<&Words>) -> String {
    let class = match i.sort {
        Sort::Film => "object.item.videoItem.movie",
        Sort::Live => "object.item.videoItem.videoBroadcast",
        Sort::Song => "object.item.audioItem.musicTrack",
        Sort::Photo => "object.item.imageItem.photo",
    };
    // It may ask for any place in a file; a stream is made while it plays.
    let how = if i.form == Form::File {
        "DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
    } else {
        "DLNA.ORG_OP=00;DLNA.ORG_CI=1;DLNA.ORG_FLAGS=01700000000000000000000000000000"
    };
    let long = if i.ms > 0 { format!(" duration=\"{}.{:03}\"", clock(i.ms), i.ms % 1000) } else { String::new() };
    let mut x = format!(
        "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\" xmlns:sec=\"http://www.sec.co.kr/\"><item id=\"1\" parentID=\"0\" restricted=\"1\"><dc:title>{}</dc:title>",
        safe(&i.title)
    );
    if !i.line.is_empty() {
        x += &if i.sort == Sort::Song { format!("<upnp:artist>{}</upnp:artist>", safe(&i.line)) } else { format!("<dc:description>{}</dc:description>", safe(&i.line)) };
    }
    if !i.picture.is_empty() {
        x += &format!("<upnp:albumArtURI>{}</upnp:albumArtURI>", safe(&i.picture));
    }
    x += &format!("<upnp:class>{class}</upnp:class><res protocolInfo=\"http-get:*:{}:{how}\"{long}>{}</res>", safe(mime), safe(&i.url));
    if let Some(w) = words {
        let u = safe(&w.url);
        x += &format!("<res protocolInfo=\"http-get:*:text/srt:*\">{u}</res><sec:CaptionInfoEx sec:type=\"srt\">{u}</sec:CaptionInfoEx><sec:CaptionInfo sec:type=\"srt\">{u}</sec:CaptionInfo>");
    }
    x + "</item></DIDL-Lite>"
}

impl Dlna {
    pub fn open(screen: &Screen) -> Result<Dlna, Problem> {
        let mut line = Line::new(screen.at, false);
        let x = line.ask("GET", &screen.page, &[], &[])?;
        if x.code != 200 {
            return Err(Problem::Strange(format!("Error {}", x.code)));
        }
        let l = services(screen.at, &screen.page, &x.text());
        let av = of(&l, "AVTransport").cloned().ok_or(Problem::Cannot)?;
        let sound = of(&l, "RenderingControl").cloned();
        let mut more = |s: &Service| if s.more.is_empty() { String::new() } else { line.ask("GET", &s.more, &[], &[]).map_or(String::new(), |a| a.text()) };
        let follows = all(&more(&av), "action").iter().any(|a| text(a, "name") == "SetNextAVTransportURI");
        let loudest = sound.as_ref().map_or(String::new(), &mut more);
        let loudest = all(&loudest, "stateVariable").iter().find(|v| text(v, "name") == "Volume").and_then(|v| text(v, "maximum").parse().ok()).filter(|n| (1..=10_000).contains(n)).unwrap_or(100);
        let sink = of(&l, "ConnectionManager").and_then(|s| soap(&mut line, s, "GetProtocolInfo", "").ok()).map_or(String::new(), |a| text(&a, "Sink"));
        Ok(Dlna {
            line,
            screen: screen.clone(),
            av,
            sound,
            follows,
            loudest,
            sink,
            given: Play::default(),
            at: 0,
            url: String::new(),
            after: None,
            base: 0,
            began: false,
            stopped: 0,
            looked: None,
            turn: 0,
            now: Now::default(),
        })
    }

    fn av(&mut self, what: &str, args: &str) -> Result<String, Result<u32, Problem>> {
        soap(&mut self.line, &self.av, what, &format!("<InstanceID>0</InstanceID>{args}"))
    }

    /// The address and the words about item `n`, as this screen wants them. `from` counts only for a stream.
    fn made(&self, n: usize, from: u64) -> Option<(String, String, u64)> {
        let mut i = self.given.items.get(n)?.clone();
        let base = if i.form == Form::Stream && from > 0 && !i.again.is_empty() { from } else { 0 };
        if base > 0 {
            i.url = i.again.replace("{ms}", &base.to_string());
            i.ms = i.ms.saturating_sub(base);
        }
        let words = self.given.words.and_then(|w| i.words.get(w)).filter(|w| w.form == "srt").cloned();
        let x = about(&i, &i.mime, words.as_ref());
        Some((i.url, x, base))
    }

    fn load(&mut self, n: usize, from: u64) -> Result<(), Problem> {
        let (url, x, base) = self.made(n, from).ok_or(Problem::Unplayable)?;
        let i = self.given.items[n].clone();
        (self.at, self.base, self.after, self.began, self.stopped) = (n, base, None, false, 0);
        self.now =
            Now { state: State::Loading, item: i.id, title: i.title, url: i.url, ms: from, length: i.ms, volume: self.now.volume, muted: self.now.muted, words: self.given.words, ..Now::default() };
        let args = format!("<CurrentURI>{}</CurrentURI><CurrentURIMetaData>{}</CurrentURIMetaData>", safe(&url), safe(&x));
        self.url = url;
        let mut r = self.av("SetAVTransportURI", &args);
        if matches!(r, Err(Ok(701 | 705))) {
            // Some want to be stopped first.
            let _ = self.av("Stop", "");
            r = self.av("SetAVTransportURI", &args);
        }
        let r = r.and_then(|_| self.av("Play", "<Speed>1</Speed>")).map_err(why);
        if let Err(p) = r {
            self.now.state = State::Failed;
            return Err(if p == Problem::Cannot { Problem::Unplayable } else { p });
        }
        // It moves only once it plays.
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            match text(&self.av("GetTransportInfo", "").map_err(why)?, "CurrentTransportState").as_str() {
                "PLAYING" | "PAUSED_PLAYBACK" => break,
                "STOPPED" | "NO_MEDIA_PRESENT" if until.saturating_duration_since(Instant::now()) < Duration::from_secs(16) => {
                    self.now.state = State::Failed;
                    return Err(Problem::Unplayable);
                }
                _ if Instant::now() > until => {
                    self.now.state = State::Failed;
                    return Err(Problem::Unplayable);
                }
                _ => std::thread::sleep(Duration::from_millis(250)),
            }
        }
        self.began = true;
        if from > base {
            // One that cannot plays from the begin, which is better than nothing.
            let _ = self.seek(from);
        }
        self.queue();
        self.looked = None;
        Ok(())
    }
    fn seek(&mut self, ms: u64) -> Result<(), Problem> {
        self.av("Seek", &format!("<Unit>REL_TIME</Unit><Target>{}</Target>", clock(ms))).map(|_| ()).map_err(why)
    }
    /// Gives it the next one, so that it goes on alone.
    fn queue(&mut self) {
        let n = self.at + 1;
        if !self.follows || self.after.is_some() {
            return;
        }
        let Some((url, x, _)) = self.made(n, 0) else { return };
        if self.av("SetNextAVTransportURI", &format!("<NextURI>{}</NextURI><NextURIMetaData>{}</NextURIMetaData>", safe(&url), safe(&x))).is_ok() {
            self.after = Some((n, url));
        }
    }

    fn loud(&mut self, what: &str, args: &str) -> Result<String, Problem> {
        let s = self.sound.as_ref().ok_or(Problem::Cannot)?;
        soap(&mut self.line, s, what, &format!("<InstanceID>0</InstanceID><Channel>Master</Channel>{args}")).map_err(why)
    }

    fn see(&mut self) -> Result<(), Problem> {
        let state = text(&self.av("GetTransportInfo", "").map_err(why)?, "CurrentTransportState");
        let p = self.av("GetPositionInfo", "").map_err(why)?;
        let mut playing = text(&p, "TrackURI");
        if playing.is_empty() && self.url.is_empty() {
            playing = self.av("GetMediaInfo", "").map_or(String::new(), |m| text(&m, "CurrentURI"));
        }
        let idle = matches!(state.as_str(), "STOPPED" | "NO_MEDIA_PRESENT" | "");
        if let Some((n, _)) = self.after.take_if(|a| a.1 == playing) {
            let (url, _, _) = self.made(n, 0).unwrap_or_default();
            let i = self.given.items[n].clone();
            (self.at, self.base, self.url, self.began, self.stopped) = (n, 0, url, true, 0);
            self.now = Now { item: i.id, title: i.title, url: i.url, length: i.ms, volume: self.now.volume, muted: self.now.muted, words: self.now.words, ..Now::default() };
            self.queue();
        }
        let ours = !self.url.is_empty() && (playing.is_empty() || playing == self.url);
        self.now.at = Instant::now();
        if !ours {
            if idle {
                if !matches!(self.now.state, State::Ended | State::Failed) {
                    self.now = Now { volume: self.now.volume, muted: self.now.muted, ..Now::default() };
                }
            } else {
                let title = text(&crate::xml::plain(&text(&p, "TrackMetaData")), "title");
                self.now = Now {
                    state: State::Other,
                    title,
                    url: playing,
                    ms: time(&text(&p, "RelTime")).unwrap_or(0),
                    length: time(&text(&p, "TrackDuration")).unwrap_or(0),
                    volume: self.now.volume,
                    muted: self.now.muted,
                    ..Now::default()
                };
            }
            return Ok(());
        }
        if idle {
            if !self.began || matches!(self.now.state, State::Ended | State::Failed | State::Idle) {
                return Ok(());
            }
            // Between two of them some say for a moment that they stopped.
            self.stopped += 1;
            if self.stopped < 3 {
                return Ok(());
            }
            self.began = false;
            // Whoever stops it long before its end wanted that.
            if self.now.length > 0 && self.now.ms + 20_000 < self.now.length {
                self.now = Now { volume: self.now.volume, muted: self.now.muted, ..Now::default() };
                return Ok(());
            }
            if self.at + 1 < self.given.items.len() {
                return self.load(self.at + 1, 0);
            }
            self.now.state = State::Ended;
            return Ok(());
        }
        self.stopped = 0;
        self.began = true;
        self.now.state = match state.as_str() {
            "PLAYING" => State::Playing,
            "PAUSED_PLAYBACK" => State::Paused,
            _ => State::Loading,
        };
        if let Some(t) = time(&text(&p, "RelTime")) {
            self.now.ms = t + self.base;
        }
        if let Some(d) = time(&text(&p, "TrackDuration")).filter(|d| *d > 0 && self.given.items.get(self.at).is_none_or(|i| i.form == Form::File || i.ms == 0)) {
            self.now.length = d + self.base;
        }
        Ok(())
    }
}

fn why(e: Result<u32, Problem>) -> Problem {
    match e {
        // No such file, a kind it does not know, or a format it cannot show.
        Ok(704 | 714 | 716) => Problem::Unplayable,
        Ok(_) => Problem::Cannot,
        Err(p) => p,
    }
}

impl Far for Dlna {
    fn plays(&self) -> Plays {
        plays::dlna(&self.sink, &self.screen.maker)
    }
    fn play(&mut self, p: Play) -> Result<(), Problem> {
        let (n, from) = (p.first, p.from);
        self.given = p;
        self.load(n, from)
    }
    fn take_up(&mut self, p: Play) -> Result<(), Problem> {
        let m = self.av("GetMediaInfo", "").map_err(why)?;
        let mut now = text(&m, "CurrentURI");
        let track = text(&self.av("GetPositionInfo", "").map_err(why)?, "TrackURI");
        if !track.is_empty() {
            now = track;
        }
        self.given = p;
        self.url.clear();
        (self.after, self.looked) = (None, None);
        // A stream may have begun anywhere: its address says where.
        let from = |i: &Item| {
            let (a, b) = i.again.split_once("{ms}")?;
            now.strip_prefix(a)?.strip_suffix(b)?.parse::<u64>().ok()
        };
        let Some((n, base)) = self.given.items.iter().enumerate().find_map(|(n, i)| if i.url == now { Some((n, 0)) } else { from(i).map(|b| (n, b)) }) else { return Ok(()) };
        let i = self.given.items[n].clone();
        (self.at, self.base, self.url, self.began) = (n, base, now, true);
        self.now = Now { state: State::Loading, item: i.id, title: i.title, url: i.url, length: i.ms, words: self.given.words, ..self.now.clone() };
        let next = text(&m, "NextURI");
        if let Some(a) = self.made(n + 1, 0).filter(|a| a.0 == next) {
            self.after = Some((n + 1, a.0));
        } else {
            self.queue();
        }
        Ok(())
    }

    fn tell(&mut self, o: Order) -> Result<(), Problem> {
        self.looked = None;
        match o {
            Order::Volume(v) => {
                let v = if v.is_finite() { v.clamp(0., 1.) } else { 0. };
                self.turn = 0;
                self.loud("SetVolume", &format!("<DesiredVolume>{}</DesiredVolume>", (v * self.loudest as f32).round() as u32)).map(|_| ())
            }
            Order::Mute(m) => {
                self.turn = 0;
                self.loud("SetMute", &format!("<DesiredMute>{}</DesiredMute>", m as u8)).map(|_| ())
            }
            _ if self.now.state == State::Other => Err(Problem::Other),
            Order::Pause => self.av("Pause", "").map(|_| ()).map_err(why),
            Order::Go => self.av("Play", "<Speed>1</Speed>").map(|_| ()).map_err(why),
            Order::To(ms) => {
                let i = self.given.items.get(self.at).ok_or(Problem::Cannot)?;
                match (i.form, i.again.is_empty()) {
                    (Form::Stream, false) => self.load(self.at, ms),
                    (Form::Stream, true) => Err(Problem::Cannot),
                    _ => self.seek(ms),
                }
            }
            // It hears of them only together with the film.
            Order::Words(w) => {
                let i = self.given.items.get(self.at).ok_or(Problem::Cannot)?;
                if w.is_some_and(|w| i.words.get(w).is_none_or(|w| w.form != "srt")) || self.plays().words != "srt" {
                    return Err(Problem::Cannot);
                }
                self.given.words = w;
                let ms = self.now.clone().moved_on().ms;
                self.load(self.at, ms)
            }
            Order::Item(n) if n < self.given.items.len() => self.load(n, 0),
            Order::Item(_) => Err(Problem::Cannot),
            Order::Stop => {
                self.now = Now { volume: self.now.volume, muted: self.now.muted, ..Now::default() };
                (self.began, self.after) = (false, None);
                self.av("Stop", "").map(|_| ()).map_err(why)
            }
        }
    }

    fn look(&mut self) -> Result<Now, Problem> {
        if self.looked.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            std::thread::sleep(Duration::from_millis(40));
            return Ok(self.now.clone());
        }
        self.see()?;
        if self.turn.is_multiple_of(5) && self.sound.is_some() {
            let most = self.loudest as f32;
            self.now.volume = self.loud("GetVolume", "").ok().and_then(|v| text(&v, "CurrentVolume").parse::<f32>().ok()).map(|v| (v / most).clamp(0., 1.));
            self.now.muted = self.loud("GetMute", "").is_ok_and(|v| matches!(text(&v, "CurrentMute").as_str(), "1" | "true" | "True"));
        }
        self.turn = self.turn.wrapping_add(1);
        self.looked = Some(Instant::now());
        Ok(self.now.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_paths() {
        assert_eq!((time("1:02:03.5"), time("0:00:00"), time("NOT_IMPLEMENTED"), time("5"), time("-1:00:00"), time("0:0:NaN")), (Some(3_723_500), Some(0), None, None, None, None));
        assert_eq!((clock(3_723_500), clock(0)), ("1:02:03".into(), "0:00:00".into()));
        let at = "192.168.1.7:80".parse().unwrap();
        let p = |u: &str| path(at, "/a/d.xml", u);
        assert_eq!([p("/c"), p("c"), p("http://192.168.1.7/c"), p("http://192.168.1.1/c"), p("https://x/c")], [Some("/c".into()), Some("/a/c".into()), Some("/c".into()), None, None]);
    }

    #[test]
    fn what_it_is_told() {
        let i = Item { title: "Tom & \"Jerry\" <1>".into(), url: "http://h/a?x=1&y=2".into(), sort: Sort::Song, line: "A & B".into(), ms: 61_005, ..Item::default() };
        let x = about(&i, "audio/flac", Some(&Words { url: "http://h/2.srt".into(), ..Words::default() }));
        assert_eq!((text(&x, "title"), text(&x, "res"), text(&x, "artist"), text(&x, "CaptionInfoEx")), (i.title, i.url, i.line, "http://h/2.srt".into()));
        assert!(x.contains("duration=\"0:01:01.005\"") && x.contains("audio/flac:DLNA.ORG_OP=01"));
    }
}
