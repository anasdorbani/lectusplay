//! Chromecast and what has it built in: messages over TLS (CASTV2), and Google's own player for everybody, the Default Media Receiver. Its messages: developers.google.com/cast/docs/media/messages.

use crate::message::Message;
use crate::player::Far;
use crate::plays::{self, Plays};
use crate::screen::*;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};
use serde_json::{Map, Value, json};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SERVICE: &str = "_googlecast._tcp.local";
/// The Default Media Receiver.
const APP: &str = "CC1AD845";
const ME: &str = "sender-0";
const DEVICE: &str = "receiver-0";
const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const MEDIA: &str = "urn:x-cast:com.google.cast.media";

pub fn screen(at: SocketAddr, called: &str, of: &dyn Fn(&str) -> String) -> Screen {
    // Bit 0 of `ca` is a picture.
    let sound_only = of("ca").parse::<u32>().is_ok_and(|c| c & 1 == 0);
    let or = |a: String| if a.is_empty() { called.to_string() } else { a };
    Screen { id: or(of("id")), way: Way::Chromecast, name: or(of("fn")), maker: "Google".into(), model: of("md"), at, page: String::new(), sound_only, apple: false }
}

/// Every Chromecast has a certificate that it made itself, so there is nobody to ask whether it is the right one. What goes over this line is no secret: names, and addresses with a ticket for one title.
#[derive(Debug)]
struct Anybody;
impl ServerCertVerifier for Anybody {
    fn verify_server_cert(&self, _: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::aws_lc_rs::default_provider().signature_verification_algorithms.supported_schemes()
    }
}

pub struct Chromecast {
    s: StreamOwned<ClientConnection, TcpStream>,
    /// What came and is not a whole packet yet.
    came: Vec<u8>,
    number: i64,
    heard: Instant,
    pinged: Instant,
    asked: Instant,
    /// The player that runs there: its session, and where to write to.
    app: Option<(String, String)>,
    media: Option<i64>,
    answers: Vec<Value>,
    given: Play,
    /// Which one of `given` it is at.
    at: usize,
    /// Its numbers for the items of its queue.
    queue: Vec<(i64, usize)>,
    now: Now,
    screen: Screen,
}

impl Chromecast {
    pub fn open(screen: &Screen) -> Result<Chromecast, Problem> {
        let wait = Duration::from_secs(5);
        let mut t = TcpStream::connect_timeout(&screen.at, wait)?;
        t.set_nodelay(true)?;
        t.set_read_timeout(Some(wait))?;
        t.set_write_timeout(Some(wait))?;
        let strange = |e: rustls::Error| Problem::Strange(e.to_string());
        let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).with_safe_default_protocol_versions().map_err(strange)?;
        let config = config.dangerous().with_custom_certificate_verifier(Arc::new(Anybody)).with_no_client_auth();
        let mut c = ClientConnection::new(Arc::new(config), ServerName::IpAddress(screen.at.ip().into())).map_err(strange)?;
        while c.is_handshaking() {
            c.complete_io(&mut t)?;
        }
        t.set_read_timeout(Some(Duration::from_millis(50)))?;
        let now = Instant::now();
        let mut c = Chromecast {
            s: StreamOwned::new(c, t),
            came: vec![],
            number: 0,
            heard: now,
            pinged: now,
            asked: now,
            app: None,
            media: None,
            answers: vec![],
            given: Play::default(),
            at: 0,
            queue: vec![],
            now: Now::default(),
            screen: screen.clone(),
        };
        c.send(DEVICE, CONNECTION, json!({"type": "CONNECT", "origin": {}}))?;
        let n = c.ask(DEVICE, RECEIVER, json!({"type": "GET_STATUS"}))?;
        c.answer(n, 8)?;
        c.join()?;
        Ok(c)
    }

    fn send(&mut self, to: &str, space: &str, v: Value) -> Result<(), Problem> {
        let m = Message { from: ME.into(), to: to.into(), space: space.into(), text: v.to_string() };
        self.s.write_all(&m.pack())?;
        self.s.flush()?;
        Ok(())
    }
    /// A question; its number comes back in the answer.
    fn ask(&mut self, to: &str, space: &str, mut v: Value) -> Result<i64, Problem> {
        self.number += 1;
        v["requestId"] = self.number.into();
        self.send(to, space, v)?;
        Ok(self.number)
    }
    fn answer(&mut self, n: i64, seconds: u64) -> Result<Value, Problem> {
        self.until(seconds, |c| c.answers.iter().position(|a| a["requestId"] == n).map(|i| c.answers.swap_remove(i)))
    }
    fn until<T>(&mut self, seconds: u64, mut f: impl FnMut(&mut Chromecast) -> Option<T>) -> Result<T, Problem> {
        let end = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(t) = f(self) {
                return Ok(t);
            }
            if Instant::now() > end {
                return Err(Problem::Away);
            }
            self.hear()?;
        }
    }

    /// Reads for at most a moment, and answers its heartbeat.
    fn hear(&mut self) -> Result<(), Problem> {
        let mut b = [0; 16 << 10];
        match self.s.read(&mut b) {
            Ok(0) => return Err(Problem::Away),
            Ok(n) => {
                self.came.extend_from_slice(&b[..n]);
                self.heard = Instant::now();
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(_) => return Err(Problem::Away),
        }
        while let Some(m) = Message::take(&mut self.came)? {
            let Ok(v) = serde_json::from_str::<Value>(&m.text) else { continue };
            match (m.space.as_str(), v["type"].as_str().unwrap_or("")) {
                (HEARTBEAT, "PING") => self.send(&m.from, HEARTBEAT, json!({"type": "PONG"}))?,
                (CONNECTION, "CLOSE") => {
                    if self.app.as_ref().is_some_and(|a| a.1 == m.from) {
                        self.gone(State::Idle);
                    } else if m.from == DEVICE {
                        return Err(Problem::Away);
                    }
                }
                (RECEIVER, "RECEIVER_STATUS") => self.device(&v["status"]),
                (MEDIA, "MEDIA_STATUS") if self.app.as_ref().is_some_and(|a| a.1 == m.from) => self.playing(&v),
                _ => {}
            }
            if v["requestId"].as_i64().is_some_and(|n| n > 0) && m.space != HEARTBEAT {
                // Answers that nobody waits for any more.
                if self.answers.len() > 20 {
                    self.answers.remove(0);
                }
                self.answers.push(v);
            }
        }
        if self.pinged.elapsed() > Duration::from_secs(5) {
            self.pinged = Instant::now();
            self.send(DEVICE, HEARTBEAT, json!({"type": "PING"}))?;
        }
        if self.heard.elapsed() > Duration::from_secs(16) { Err(Problem::Away) } else { Ok(()) }
    }

    fn gone(&mut self, s: State) {
        self.app = None;
        self.media = None;
        // That it ended or failed stays said when its player closes.
        if s == State::Other || !matches!(self.now.state, State::Ended | State::Failed) {
            self.now = Now { state: s, volume: self.now.volume, muted: self.now.muted, ..Now::default() };
        }
    }

    /// What the device says: how loud it is, and which app runs.
    fn device(&mut self, s: &Value) {
        let v = &s["volume"];
        if v.is_object() {
            self.now.volume = v["level"].as_f64().map(|l| l as f32).filter(|_| v["controlType"] != "fixed");
            self.now.muted = v["muted"].as_bool().unwrap_or(false);
        }
        let app = &s["applications"][0];
        let of = |k: &str| app[k].as_str().unwrap_or("").to_string();
        if app["appId"] == APP {
            let new = (of("sessionId"), of("transportId"));
            if self.app.as_ref().is_some_and(|a| *a != new) {
                self.gone(State::Idle);
            }
            self.app = Some(new);
        } else if app.is_object() && app["isIdleScreen"] != true {
            self.gone(State::Other);
            self.now.title = Some(of("statusText")).filter(|t| !t.is_empty()).unwrap_or_else(|| of("displayName"));
        } else {
            self.gone(State::Idle);
        }
    }

    /// Goes to the player that runs there, if one does.
    fn join(&mut self) -> Result<(), Problem> {
        let Some((_, to)) = self.app.clone() else { return Ok(()) };
        self.send(&to, CONNECTION, json!({"type": "CONNECT", "origin": {}}))?;
        let n = self.ask(&to, MEDIA, json!({"type": "GET_STATUS"}))?;
        self.answer(n, 8)?;
        Ok(())
    }

    /// What its player says. It sends only what changed.
    fn playing(&mut self, v: &Value) {
        let s = &v["status"][0];
        if !s.is_object() {
            if self.media.is_some() || self.now.state == State::Other {
                self.media = None;
                self.gone_from_player();
            }
            return;
        }
        self.media = s["mediaSessionId"].as_i64().or(self.media);
        for i in s["items"].as_array().into_iter().flatten() {
            if let (Some(n), Some(at)) = (i["itemId"].as_i64(), self.which(&i["media"])) {
                self.queue.retain(|q| q.0 != n);
                self.queue.push((n, at));
            }
        }
        let mut now = std::mem::take(&mut self.now).moved_on();
        let m = &s["media"];
        let known = if m.is_object() { Some(self.which(m)) } else { s["currentItemId"].as_i64().and_then(|n| self.queue.iter().find(|q| q.0 == n)).map(|q| Some(q.1)) };
        if let Some(k) = known {
            let text = |v: &Value| v.as_str().unwrap_or("").to_string();
            match k {
                Some(at) => {
                    let i = &self.given.items[at];
                    self.at = at;
                    (now.item, now.title, now.url, now.length) = (i.id.clone(), i.title.clone(), i.url.clone(), i.ms);
                }
                None => (now.item, now.title, now.url, now.length) = (String::new(), text(&m["metadata"]["title"]), text(&m["contentId"]), 0),
            }
        }
        if let Some(d) = m["duration"].as_f64().filter(|d| *d > 0.) {
            now.length = (d * 1000.) as u64;
        }
        if let Some(t) = s["currentTime"].as_f64() {
            now.ms = (t.max(0.) * 1000.) as u64;
        }
        if let Some(l) = s["activeTrackIds"].as_array() {
            now.words = l.first().and_then(|n| n.as_u64()).and_then(|n| (n as usize).checked_sub(1));
        }
        let ours = !now.item.is_empty() || self.given.items.iter().any(|i| i.url == now.url);
        now.state = match s["playerState"].as_str().unwrap_or("") {
            _ if !ours => State::Other,
            "PLAYING" => State::Playing,
            "PAUSED" => State::Paused,
            "BUFFERING" | "LOADING" => State::Loading,
            "IDLE" => match s["idleReason"].as_str().unwrap_or("") {
                "FINISHED" if s["loadingItemId"].is_null() && self.at + 1 >= self.given.items.len() => State::Ended,
                "ERROR" => State::Failed,
                "CANCELLED" => State::Idle,
                _ => State::Loading,
            },
            _ => now.state,
        };
        self.now = now;
    }
    fn gone_from_player(&mut self) {
        if !matches!(self.now.state, State::Ended | State::Failed | State::Loading) {
            self.now = Now { volume: self.now.volume, muted: self.now.muted, ..Now::default() };
        }
    }
    fn which(&self, m: &Value) -> Option<usize> {
        let id = m["customData"]["item"].as_str();
        let l = &self.given.items;
        // The same id may stand there twice; the address says which.
        l.iter().position(|i| m["contentId"] == i.url.as_str()).or_else(|| l.iter().position(|i| Some(i.id.as_str()) == id && !i.id.is_empty()))
    }

    fn start(&mut self) -> Result<String, Problem> {
        if self.app.is_none() {
            let n = self.ask(DEVICE, RECEIVER, json!({"type": "LAUNCH", "appId": APP}))?;
            self.until(20, |c| if c.answers.iter().any(|a| a["requestId"] == n && a["type"] != "RECEIVER_STATUS") { Some(Err(Problem::Cannot)) } else { c.app.is_some().then_some(Ok(())) })??;
            self.join()?;
        }
        self.app.as_ref().map(|a| a.1.clone()).ok_or(Problem::Away)
    }

    /// Tells the player something about what plays.
    fn say(&mut self, v: Value) -> Result<(), Problem> {
        if self.now.state == State::Other {
            return Err(Problem::Other);
        }
        let (Some((_, to)), Some(m)) = (self.app.clone(), self.media) else { return Err(Problem::Cannot) };
        let mut v = v;
        v["mediaSessionId"] = m.into();
        let n = self.ask(&to, MEDIA, v)?;
        let a = self.answer(n, 10)?;
        match a["type"].as_str().unwrap_or("") {
            "MEDIA_STATUS" | "RECEIVER_STATUS" => Ok(()),
            "LOAD_FAILED" => Err(Problem::Unplayable),
            _ => Err(Problem::Cannot),
        }
    }
}

/// `words` begins at 0, its tracks at 1.
fn tracks(w: Option<usize>, i: &Item) -> Value {
    json!(w.filter(|n| i.words.get(*n).is_some_and(|w| w.form == "vtt")).map(|n| n + 1).into_iter().collect::<Vec<_>>())
}

fn media(i: &Item) -> Value {
    let mut m = Map::new();
    let mut put = |k: &str, v: Value| drop(m.insert(k.into(), v));
    put("contentId", i.url.as_str().into());
    put("contentUrl", i.url.as_str().into());
    put("contentType", i.mime.as_str().into());
    put("streamType", if i.sort == Sort::Live { "LIVE" } else { "BUFFERED" }.into());
    put("customData", json!({"item": i.id}));
    if i.ms > 0 {
        put("duration", (i.ms as f64 / 1000.).into());
    }
    if let Some((sound, picture)) = match i.form {
        Form::PiecesTs => Some(("ts", "mpeg2_ts")),
        Form::PiecesMp4 => Some(("fmp4", "fmp4")),
        _ => None,
    } {
        put("hlsSegmentFormat", sound.into());
        put("hlsVideoSegmentFormat", picture.into());
    }
    let (kind, line) = match i.sort {
        Sort::Film | Sort::Live => (1, "subtitle"),
        Sort::Song => (3, "artist"),
        Sort::Photo => (4, "artist"),
    };
    let pictures = if i.picture.is_empty() { json!([]) } else { json!([{"url": i.picture}]) };
    put("metadata", json!({"metadataType": kind, "title": i.title, line: i.line, "images": pictures}));
    let l = i.words.iter().enumerate().filter(|w| w.1.form == "vtt");
    let l: Vec<Value> = l.map(|(n, w)| json!({"trackId": n + 1, "type": "TEXT", "subtype": "SUBTITLES", "trackContentId": w.url, "trackContentType": "text/vtt", "name": w.name, "language": if w.language.is_empty() { "und" } else { &w.language }})).collect();
    if !l.is_empty() {
        put("tracks", l.into());
    }
    m.into()
}

impl Far for Chromecast {
    fn plays(&self) -> Plays {
        plays::chromecast(&self.screen.model, self.screen.sound_only)
    }

    fn play(&mut self, p: Play) -> Result<(), Problem> {
        let i = p.items.get(p.first).ok_or(Problem::Unplayable)?.clone();
        let to = self.start()?;
        let from = p.from as f64 / 1000.;
        let v = if p.items.len() == 1 {
            json!({"type": "LOAD", "media": media(&i), "autoplay": true, "currentTime": from, "activeTrackIds": tracks(p.words, &i)})
        } else {
            let l: Vec<Value> = p.items.iter().map(|i| json!({"media": media(i), "autoplay": true, "preloadTime": 10, "activeTrackIds": tracks(p.words, i)})).collect();
            json!({"type": "QUEUE_LOAD", "items": l, "startIndex": p.first, "currentTime": from, "repeatMode": "REPEAT_OFF"})
        };
        (self.at, self.media) = (p.first, None);
        self.queue.clear();
        self.now = Now { state: State::Loading, item: i.id, title: i.title, url: i.url, ms: p.from, length: i.ms, volume: self.now.volume, muted: self.now.muted, ..Now::default() };
        self.given = p;
        let n = self.ask(&to, MEDIA, v)?;
        let a = self.answer(n, 30)?;
        let no = match a["type"].as_str().unwrap_or("") {
            "MEDIA_STATUS" => return Ok(()),
            "LOAD_FAILED" => Problem::Unplayable,
            "LOAD_CANCELLED" => Problem::Other,
            t => Problem::Strange(t.chars().take(100).collect()),
        };
        self.now.state = State::Failed;
        Err(no)
    }

    fn take_up(&mut self, p: Play) -> Result<(), Problem> {
        self.at = p.first;
        self.given = p;
        if let Some((_, to)) = self.app.clone() {
            let n = self.ask(&to, MEDIA, json!({"type": "GET_STATUS"}))?;
            self.answer(n, 8)?;
        }
        Ok(())
    }

    fn tell(&mut self, o: Order) -> Result<(), Problem> {
        match o {
            Order::Pause => self.say(json!({"type": "PAUSE"})),
            Order::Go => self.say(json!({"type": "PLAY"})),
            Order::To(ms) => self.say(json!({"type": "SEEK", "currentTime": ms as f64 / 1000.})),
            Order::Words(w) => {
                let i = self.given.items.get(self.at).ok_or(Problem::Cannot)?;
                let l = tracks(w, i);
                if w.is_some() && l == json!([]) {
                    return Err(Problem::Cannot);
                }
                self.given.words = w;
                self.say(json!({"type": "EDIT_TRACKS_INFO", "activeTrackIds": l}))
            }
            Order::Item(n) if n < self.given.items.len() => {
                if n == self.at {
                    self.say(json!({"type": "SEEK", "currentTime": 0}))
                } else {
                    self.say(json!({"type": "QUEUE_UPDATE", "jump": n as i64 - self.at as i64}))
                }
            }
            Order::Item(_) => Err(Problem::Cannot),
            Order::Volume(_) | Order::Mute(_) => {
                if self.now.volume.is_none() {
                    return Err(Problem::Cannot);
                }
                let v = match o {
                    Order::Volume(l) => json!({"level": if l.is_finite() { l.clamp(0., 1.) } else { 0. }}),
                    Order::Mute(m) => json!({"muted": m}),
                    _ => json!({}),
                };
                let n = self.ask(DEVICE, RECEIVER, json!({"type": "SET_VOLUME", "volume": v}))?;
                self.answer(n, 8).map(|_| ())
            }
            Order::Stop => {
                if self.now.state == State::Other {
                    return Err(Problem::Other);
                }
                if let Some((session, _)) = self.app.clone() {
                    self.now.state = State::Idle;
                    let n = self.ask(DEVICE, RECEIVER, json!({"type": "STOP", "sessionId": session}))?;
                    self.answer(n, 8)?;
                }
                Ok(())
            }
        }
    }

    fn look(&mut self) -> Result<Now, Problem> {
        self.hear()?;
        // Its player has its own idea of the time; ours goes on alone in between.
        if self.asked.elapsed() > Duration::from_secs(10) {
            self.asked = Instant::now();
            if let Some((_, to)) = self.app.clone() {
                self.ask(&to, MEDIA, json!({"type": "GET_STATUS"}))?;
            }
        }
        Ok(self.now.clone())
    }
}
