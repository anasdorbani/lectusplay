//! Screens that are none: a DLNA renderer, a Chromecast with its own certificate, and an AirPlay screen of the first kind, all on 127.0.0.1. They play with the clock.
#![allow(dead_code)]

use lectusplay_cast::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const HERE: Ipv4Addr = Ipv4Addr::LOCALHOST;
pub static LONG: AtomicU64 = AtomicU64::new(0);

pub fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(15), "no {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Where something is, by the clock.
#[derive(Clone, Default)]
pub struct Tape {
    pub url: String,
    pub words: String,
    pub ms: u64,
    pub since: Option<Instant>,
    pub length: u64,
    /// Stopped, and not only standing still.
    pub off: bool,
}
impl Tape {
    fn new(url: &str, ms: u64, length: u64) -> Tape {
        Tape { url: url.into(), ms, length, since: Some(Instant::now()), ..Tape::default() }
    }
    pub fn at(&self) -> u64 {
        (self.ms + self.since.map_or(0, |s| s.elapsed().as_millis() as u64)).min(self.length)
    }
    fn over(&self) -> bool {
        self.length > 0 && self.at() >= self.length
    }
    fn hold(&mut self) {
        (self.ms, self.since) = (self.at(), None);
    }
}

/// One question of the web: method, path, headers, body.
fn question(r: &mut impl BufRead) -> Option<(String, String, String, String)> {
    let mut line = String::new();
    r.read_line(&mut line).ok().filter(|n| *n > 0)?;
    let mut p = line.split(' ');
    let (m, path) = (p.next()?.to_string(), p.next()?.to_string());
    let (mut head, mut n) = (String::new(), 0);
    loop {
        let mut l = String::new();
        r.read_line(&mut l).ok()?;
        if l.trim().is_empty() {
            break;
        }
        if let Some(x) = l.to_lowercase().strip_prefix("content-length:") {
            n = x.trim().parse().ok()?;
        }
        head += &l;
    }
    let mut b = vec![0; n];
    r.read_exact(&mut b).ok()?;
    Some((m, path, head, String::from_utf8(b).ok()?))
}
fn listen(over: Arc<AtomicBool>, each: impl Fn(TcpStream) + Send + Sync + 'static) -> u16 {
    let l = TcpListener::bind((HERE, 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    l.set_nonblocking(true).unwrap();
    let each = Arc::new(each);
    std::thread::spawn(move || {
        while !over.load(SeqCst) {
            match l.accept() {
                Ok((c, _)) => {
                    c.set_nonblocking(false).unwrap();
                    let each = each.clone();
                    std::thread::spawn(move || each(c));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });
    port
}

fn plain(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}
fn safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn arg(b: &str, k: &str) -> String {
    b.split(&format!("<{k}>")).nth(1).and_then(|r| r.split(&format!("</{k}>")).next()).map_or(String::new(), plain)
}
fn clock(ms: u64) -> String {
    format!("{}:{:02}:{:02}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60)
}

// ---- DLNA

#[derive(Clone)]
pub struct Manners {
    pub maker: &'static str,
    pub sink: &'static str,
    /// It takes the next one.
    pub follows: bool,
    pub seeks: bool,
    /// A new address only when it stands still.
    pub proud: bool,
    /// This it cannot play.
    pub refuses: &'static str,
}
impl Default for Manners {
    fn default() -> Manners {
        Manners { maker: "Samsung Electronics", sink: "http-get:*:video/mp4:*,http-get:*:audio/mpeg:*", follows: true, seeks: true, proud: false, refuses: "nothing" }
    }
}

pub struct Tv {
    pub port: u16,
    pub udp: u16,
    pub m: Manners,
    pub tape: Mutex<Option<Tape>>,
    pub next: Mutex<Option<(String, String)>>,
    pub volume: AtomicUsize,
    pub asked: Mutex<Vec<String>>,
    pub silent: AtomicBool,
    over: Arc<AtomicBool>,
}
impl Drop for Tv {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
    }
}

/// How long a stand-in finds a film to be: it stands in its address, "...-<ms>.mp4". All others are as long as [`LONG`].
fn long(url: &str) -> u64 {
    url.rsplit(['-', '/']).next().and_then(|n| n.split('.').next()).and_then(|n| n.parse().ok()).unwrap_or(LONG.load(SeqCst))
}

impl Tv {
    pub fn new(m: Manners) -> Arc<Tv> {
        let over = Arc::new(AtomicBool::new(false));
        let slot: Arc<OnceLock<std::sync::Weak<Tv>>> = Arc::default();
        let s = slot.clone();
        let port = listen(over.clone(), move |c| {
            if let Some(t) = s.get().and_then(|t| t.upgrade()) {
                t.serve(c);
            }
        });
        let u = UdpSocket::bind((HERE, 0)).unwrap();
        u.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
        let tv = Arc::new(Tv {
            port,
            udp: u.local_addr().unwrap().port(),
            m,
            tape: Mutex::default(),
            next: Mutex::default(),
            volume: AtomicUsize::new(10),
            asked: Mutex::default(),
            silent: AtomicBool::new(false),
            over: over.clone(),
        });
        let _ = slot.set(Arc::downgrade(&tv));
        std::thread::spawn(move || {
            let mut b = [0; 2000];
            while !over.load(SeqCst) {
                let Ok((n, from)) = u.recv_from(&mut b) else { continue };
                let q = String::from_utf8_lossy(&b[..n]).into_owned();
                if q.starts_with("M-SEARCH * HTTP/1.1\r\n") && q.contains("MAN: \"ssdp:discover\"\r\n") && q.contains("ST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n") {
                    // One that is wrong, one that names a place outside of itself, and the right one.
                    for l in ["nonsense".into(), "http://127.0.0.2:9/x".into(), format!("http://127.0.0.1:{port}/desc/tv.xml")] {
                        let _ = u.send_to(
                            format!("HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLocation: {l}\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\nUSN: uuid:1-2\r\n\r\n").as_bytes(),
                            from,
                        );
                    }
                }
            }
        });
        tv
    }
    pub fn at(&self) -> SocketAddr {
        (HERE, self.port).into()
    }
    pub fn count(&self, what: &str) -> usize {
        self.asked.lock().unwrap().iter().filter(|a| a.starts_with(what)).count()
    }
    pub fn url(&self) -> String {
        self.tape.lock().unwrap().as_ref().map_or(String::new(), |t| t.url.clone())
    }

    fn serve(&self, c: TcpStream) {
        if self.silent.load(SeqCst) {
            return;
        }
        let mut r = BufReader::new(c.try_clone().unwrap());
        let Some((_, path, head, body)) = question(&mut r) else { return };
        let (code, b) = match path.as_str() {
            "/desc/tv.xml" => (200, self.description()),
            "/desc/av.xml" => (200, format!("<scpd><actionList><action><name>Play</name></action>{}</actionList></scpd>", if self.m.follows { "<action><name>SetNextAVTransportURI</name></action>" } else { "" })),
            "/desc/rc.xml" => (200, "<scpd><serviceStateTable><stateVariable><name>Mute</name></stateVariable><stateVariable><name>Volume</name><allowedValueRange><minimum>0</minimum><maximum>50</maximum></allowedValueRange></stateVariable></serviceStateTable></scpd>".into()),
            p if p.starts_with("/ctl") => {
                let what = head.lines().find_map(|l| l.split_once(": ").filter(|l| l.0.eq_ignore_ascii_case("soapaction"))).and_then(|l| l.1.trim_matches('"').split_once('#')).map_or(String::new(), |x| x.1.to_string());
                assert!(body.contains(&format!("<u:{what} xmlns:u=\"urn:schemas-upnp-org:service:")), "{body}");
                match self.does(&what, &body) {
                    Ok(v) => (200, format!("<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><u:{what}Response xmlns:u=\"x\">{v}</u:{what}Response></s:Body></s:Envelope>")),
                    Err(n) => (500, format!("<s:Envelope><s:Body><s:Fault><detail><UPnPError><errorCode>{n}</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>")),
                }
            }
            _ => (404, String::new()),
        };
        // In pieces, as many of them send.
        let _ = write!(&c, "HTTP/1.1 {code} X\r\nContent-Type: text/xml\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{b}\r\n0\r\n\r\n", b.len());
    }
    fn description(&self) -> String {
        let s = |k: &str, more: &str| {
            format!(
                "<service><serviceType>urn:schemas-upnp-org:service:{k}:1</serviceType><serviceId>x</serviceId><SCPDURL>{more}</SCPDURL><controlURL>/ctl/{k}</controlURL><eventSubURL>/e</eventSubURL></service>"
            )
        };
        format!(
            "<?xml version=\"1.0\"?><root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device><deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType><friendlyName>Kids&apos; room</friendlyName><manufacturer>{}</manufacturer><modelName>UE40</modelName><UDN>uuid:1-2</UDN><serviceList>{}{}{}</serviceList></device></root>",
            self.m.maker,
            s("AVTransport", "av.xml"),
            s("RenderingControl", "/desc/rc.xml"),
            s("ConnectionManager", "")
        )
    }

    fn does(&self, what: &str, b: &str) -> Result<String, u32> {
        if !what.starts_with("Get") {
            self.asked.lock().unwrap().push(format!("{what} {}{}", arg(b, "CurrentURI"), arg(b, "Target")));
        }
        let mut t = self.tape.lock().unwrap();
        // At its end it goes on with the next one, if it has one.
        if t.as_ref().is_some_and(|t| t.over() && !t.off) {
            let was = t.as_ref().unwrap();
            // It did so when the last one was over, not when somebody asks.
            let ago = was.ms + was.since.map_or(0, |s| s.elapsed().as_millis() as u64) - was.length;
            match self.next.lock().unwrap().take() {
                Some((u, _)) => *t = Some(Tape { since: Some(Instant::now() - Duration::from_millis(ago)), ..Tape::new(&u, 0, long(&u)) }),
                None => t.as_mut().unwrap().off = true,
            }
        }
        match what {
            "GetProtocolInfo" => Ok(format!("<Source></Source><Sink>{}</Sink>", self.m.sink)),
            "SetAVTransportURI" => {
                if self.m.proud && t.as_ref().is_some_and(|t| !t.off) {
                    return Err(705);
                }
                let (u, x) = (arg(b, "CurrentURI"), arg(b, "CurrentURIMetaData"));
                assert!(x.contains(&format!(">{}</res>", safe(&u))) && x.contains("<dc:title>"), "{x}");
                if u.contains(self.m.refuses) {
                    return Err(714);
                }
                let words = x.split("CaptionInfoEx sec:type=\"srt\">").nth(1).and_then(|r| r.split('<').next()).unwrap_or("").to_string();
                self.next.lock().unwrap().take();
                *t = Some(Tape { words, off: true, since: None, ..Tape::new(&u, 0, long(&u)) });
                Ok(String::new())
            }
            "SetNextAVTransportURI" => {
                *self.next.lock().unwrap() = Some((arg(b, "NextURI"), arg(b, "NextURIMetaData")));
                Ok(String::new())
            }
            "GetTransportInfo" => {
                let s = match &*t {
                    None => "NO_MEDIA_PRESENT",
                    Some(t) if t.off => "STOPPED",
                    // It needs a moment.
                    Some(t) if t.since.is_some_and(|s| s.elapsed() < Duration::from_millis(100)) => "TRANSITIONING",
                    Some(t) if t.since.is_some() => "PLAYING",
                    _ => "PAUSED_PLAYBACK",
                };
                Ok(format!("<CurrentTransportState>{s}</CurrentTransportState><CurrentTransportStatus>OK</CurrentTransportStatus><CurrentSpeed>1</CurrentSpeed>"))
            }
            "GetPositionInfo" => {
                let t = t.clone().unwrap_or_default();
                Ok(format!(
                    "<Track>1</Track><TrackDuration>{}</TrackDuration><TrackMetaData></TrackMetaData><TrackURI>{}</TrackURI><RelTime>{}</RelTime><AbsTime>NOT_IMPLEMENTED</AbsTime>",
                    clock(t.length),
                    safe(&t.url),
                    clock(t.at())
                ))
            }
            "GetMediaInfo" => {
                let u = t.clone().unwrap_or_default().url;
                Ok(format!("<CurrentURI>{}</CurrentURI><NextURI>{}</NextURI>", safe(&u), safe(&self.next.lock().unwrap().clone().unwrap_or_default().0)))
            }
            "GetVolume" => Ok(format!("<CurrentVolume>{}</CurrentVolume>", self.volume.load(SeqCst))),
            "SetVolume" => {
                self.volume.store(arg(b, "DesiredVolume").parse().unwrap(), SeqCst);
                Ok(String::new())
            }
            "GetMute" => Ok("<CurrentMute>0</CurrentMute>".into()),
            _ => {
                let t = t.as_mut().ok_or(701u32)?;
                match what {
                    "Play" => (t.off, t.since) = (false, Some(Instant::now())),
                    "Pause" => t.hold(),
                    "Stop" => {
                        t.hold();
                        t.off = true;
                    }
                    "Seek" if !self.m.seeks || t.off => return Err(710),
                    "Seek" => {
                        let l: Vec<u64> = arg(b, "Target").split(':').map(|n| n.parse().unwrap()).collect();
                        t.ms = (l[0] * 3600 + l[1] * 60 + l[2]) * 1000;
                        t.since = t.since.map(|_| Instant::now() - Duration::from_millis(200));
                    }
                    _ => return Err(401),
                }
                Ok(String::new())
            }
        }
    }
}

// ---- Chromecast

#[derive(Default)]
struct Box_ {
    app: Option<(&'static str, String)>,
    items: Vec<Value>,
    at: usize,
    tape: Option<Tape>,
    idle: Option<&'static str>,
    session: i64,
    tracks: Value,
    volume: f64,
    launches: usize,
}
pub struct Stick {
    pub port: u16,
    pub mdns: u16,
    state: Mutex<Box_>,
    /// All that was sent to it, but for heartbeats and questions.
    pub asked: Mutex<Vec<Value>>,
    pub lines: AtomicUsize,
    /// Cuts all its lines when it changes.
    pub cut: AtomicUsize,
    /// It answers nothing and nobody.
    pub deaf: AtomicBool,
    pub pongs: AtomicUsize,
    over: Arc<AtomicBool>,
}
impl Drop for Stick {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
    }
}

/// A certificate that it made itself, new for every run.
fn own() -> Arc<ServerConfig> {
    static C: OnceLock<Arc<ServerConfig>> = OnceLock::new();
    C.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("cast-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (k, c, k8) = (d.join("k.pem"), d.join("c.der"), d.join("k.der"));
        let run = |a: &[&str]| assert!(Command::new("openssl").args(a).output().expect("openssl").status.success());
        run(&["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=stand-in", "-days", "2", "-keyout", k.to_str().unwrap(), "-outform", "DER", "-out", c.to_str().unwrap()]);
        run(&["pkcs8", "-topk8", "-nocrypt", "-in", k.to_str().unwrap(), "-outform", "DER", "-out", k8.to_str().unwrap()]);
        let (c, k) = (CertificateDer::from(std::fs::read(c).unwrap()), PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(std::fs::read(k8).unwrap())));
        std::fs::remove_dir_all(d).unwrap();
        let b = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).with_safe_default_protocol_versions().unwrap();
        Arc::new(b.with_no_client_auth().with_single_cert(vec![c], k).unwrap())
    })
    .clone()
}

fn varint(b: &mut Vec<u8>, mut n: usize) {
    while n > 127 {
        b.push(n as u8 & 127 | 128);
        n >>= 7;
    }
    b.push(n as u8);
}
fn packet(from: &str, to: &str, space: &str, v: &Value) -> Vec<u8> {
    let mut b = vec![0x08, 0x00];
    for (tag, s) in [(0x12, from), (0x1a, to), (0x22, space)] {
        b.push(tag);
        varint(&mut b, s.len());
        b.extend(s.bytes());
    }
    b.extend([0x28, 0x00, 0x32]);
    let t = v.to_string();
    varint(&mut b, t.len());
    b.extend(t.bytes());
    [(b.len() as u32).to_be_bytes().to_vec(), b].concat()
}
/// (from, to, space, text)
fn unpack(b: &[u8]) -> [String; 4] {
    let (mut o, mut i): ([String; 4], usize) = (Default::default(), 0);
    while i < b.len() {
        let tag = b[i];
        i += 1;
        let (mut n, mut s) = (0usize, 0);
        loop {
            n |= (b[i] as usize & 127) << s;
            s += 7;
            i += 1;
            if b[i - 1] < 128 {
                break;
            }
        }
        if tag & 7 == 2 {
            let k = match tag >> 3 {
                2 => 0,
                3 => 1,
                4 => 2,
                6 => 3,
                t => panic!("field {t}"),
            };
            o[k] = String::from_utf8(b[i..i + n].to_vec()).unwrap();
            i += n;
        } else {
            assert_eq!((tag & 7, n), (0, 0));
        }
    }
    o
}

const TO: &str = "web-7";

impl Stick {
    pub fn new() -> Arc<Stick> {
        let over = Arc::new(AtomicBool::new(false));
        let slot: Arc<OnceLock<std::sync::Weak<Stick>>> = Arc::default();
        let s = slot.clone();
        let port = listen(over.clone(), move |c| {
            if let Some(t) = s.get().and_then(|t| t.upgrade()) {
                t.lines.fetch_add(1, SeqCst);
                let _ = t.serve(c);
            }
        });
        let u = UdpSocket::bind((HERE, 0)).unwrap();
        let mdns = u.local_addr().unwrap().port();
        let state = Mutex::new(Box_ { volume: 0.5, tracks: json!([]), ..Box_::default() });
        let k = Arc::new(Stick {
            port,
            mdns,
            state,
            asked: Mutex::default(),
            lines: AtomicUsize::new(0),
            cut: AtomicUsize::new(0),
            deaf: AtomicBool::new(false),
            pongs: AtomicUsize::new(0),
            over: over.clone(),
        });
        let _ = slot.set(Arc::downgrade(&k));
        responder(u, over, port);
        k
    }
    pub fn screen(&self) -> Screen {
        Screen {
            id: "k1".into(),
            way: Way::Chromecast,
            name: "Kitchen".into(),
            maker: "Google".into(),
            model: "Chromecast".into(),
            at: (HERE, self.port).into(),
            page: String::new(),
            sound_only: false,
            apple: false,
        }
    }
    pub fn count(&self, what: &str) -> usize {
        self.asked.lock().unwrap().iter().filter(|v| v["type"] == what).count()
    }
    pub fn last(&self, what: &str) -> Value {
        self.asked.lock().unwrap().iter().rfind(|v| v["type"] == what).cloned().unwrap_or_default()
    }
    /// Another app begins there.
    pub fn taken(&self) {
        let mut s = self.state.lock().unwrap();
        (s.app, s.tape) = (Some(("ABCD1234", "x-1".into())), None);
    }
    pub fn launches(&self) -> usize {
        self.state.lock().unwrap().launches
    }

    fn device(s: &Box_) -> Value {
        let app = s.app.as_ref().map(|(id, session)| json!([{"appId": id, "displayName": "Default Media Receiver", "statusText": if *id == "CC1AD845" { "" } else { "Songs of the sea" }, "sessionId": session, "transportId": if *id == "CC1AD845" { TO } else { "web-9" }, "isIdleScreen": false, "namespaces": []}]));
        json!({"type": "RECEIVER_STATUS", "requestId": 0, "status": {"applications": app.unwrap_or(json!([{"appId": "E8C28D3C", "displayName": "Backdrop", "isIdleScreen": true, "sessionId": "b", "transportId": "b"}])), "volume": {"controlType": "attenuation", "level": s.volume, "muted": false}}})
    }
    /// `whole`: what plays stands in it only when it is asked for, or new.
    fn media(s: &Box_, whole: bool) -> Value {
        let Some(t) = &s.tape else { return json!({"type": "MEDIA_STATUS", "requestId": 0, "status": []}) };
        let state = if s.idle.is_some() {
            "IDLE"
        } else if t.since.is_some() {
            "PLAYING"
        } else {
            "PAUSED"
        };
        let mut m = json!({"mediaSessionId": s.session, "playbackRate": 1, "playerState": state, "currentTime": t.at() as f64 / 1000., "supportedMediaCommands": 15, "volume": {"level": 1, "muted": false}, "activeTrackIds": s.tracks, "currentItemId": s.at + 1});
        if let Some(i) = s.idle {
            m["idleReason"] = i.into();
        }
        if whole {
            m["media"] = s.items[s.at]["media"].clone();
            m["media"]["duration"] = json!(t.length as f64 / 1000.);
            if s.items.len() > 1 {
                m["items"] = s.items.iter().enumerate().map(|(n, i)| json!({"itemId": n + 1, "media": i["media"], "orderId": n})).collect();
            }
        }
        json!({"type": "MEDIA_STATUS", "requestId": 0, "status": [m]})
    }
    fn begin(s: &mut Box_, at: usize, ms: u64) -> bool {
        let u = s.items[at]["media"]["contentId"].as_str().unwrap().to_string();
        (s.at, s.session, s.idle) = (at, s.session + 1, None);
        s.tape = Some(Tape::new(&u, ms, long(&u)));
        s.tracks = s.items[at]["activeTrackIds"].clone();
        !u.contains("bad")
    }

    fn serve(&self, c: TcpStream) -> std::io::Result<()> {
        if self.deaf.load(SeqCst) {
            return Ok(());
        }
        let cut = self.cut.load(SeqCst);
        c.set_read_timeout(Some(Duration::from_millis(20)))?;
        let mut t = StreamOwned::new(ServerConnection::new(own()).unwrap(), c);
        let (mut b, mut joined, mut inside, mut said, mut pinged) = (vec![], false, false, (0i64, 0usize), Instant::now());
        loop {
            if self.cut.load(SeqCst) != cut || self.over.load(SeqCst) {
                return Ok(());
            }
            let mut p = [0; 4096];
            match t.read(&mut p) {
                Ok(0) => return Ok(()),
                Ok(n) => b.extend_from_slice(&p[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(e) => return Err(e),
            }
            if joined && pinged.elapsed() > Duration::from_millis(500) {
                pinged = Instant::now();
                t.write_all(&packet("receiver-0", "sender-0", "urn:x-cast:com.google.cast.tp.heartbeat", &json!({"type": "PING"})))?;
            }
            while b.len() >= 4 && b.len() >= 4 + u32::from_be_bytes(b[..4].try_into().unwrap()) as usize {
                let n = u32::from_be_bytes(b[..4].try_into().unwrap()) as usize;
                let m = unpack(&b.drain(..n + 4).collect::<Vec<_>>()[4..]);
                let v: Value = serde_json::from_str(&m[3]).unwrap();
                let space = m[2].strip_prefix("urn:x-cast:com.google.cast.").unwrap();
                match (space, v["type"].as_str().unwrap()) {
                    ("tp.connection", "CONNECT") if m[1] == "receiver-0" => joined = true,
                    ("tp.connection", "CONNECT") => inside = m[1] == TO,
                    ("tp.heartbeat", "PING") => t.write_all(&packet("receiver-0", "sender-0", &m[2], &json!({"type": "PONG"})))?,
                    ("tp.heartbeat", "PONG") => drop(self.pongs.fetch_add(1, SeqCst)),
                    // Whoever did not say hello is thrown out.
                    _ if !joined || m[1] == TO && !inside => return Ok(()),
                    _ => {
                        let mut a = self.does(&m[1], &v);
                        a["requestId"] = v["requestId"].clone();
                        let from = if a["type"] == "RECEIVER_STATUS" { "receiver-0" } else { TO };
                        let space = if from == TO { "urn:x-cast:com.google.cast.media" } else { "urn:x-cast:com.google.cast.receiver" };
                        t.write_all(&packet(from, "sender-0", space, &a))?;
                    }
                }
            }
            // What changes by itself is said to everybody.
            let mut s = self.state.lock().unwrap();
            let is = (s.session, s.idle.map_or(0, |_| 1));
            if s.tape.as_ref().is_some_and(|t| t.over()) && s.idle.is_none() {
                if s.at + 1 < s.items.len() {
                    let n = s.at + 1;
                    Stick::begin(&mut s, n, 0);
                } else {
                    s.idle = Some("FINISHED");
                }
            }
            let new = (s.session, s.idle.map_or(0, |_| 1));
            if inside && (new != is || new != said) {
                said = new;
                let m = Stick::media(&s, true);
                drop(s);
                t.write_all(&packet(TO, "*", "urn:x-cast:com.google.cast.media", &m))?;
            }
        }
    }

    fn does(&self, to: &str, v: &Value) -> Value {
        let kind = v["type"].as_str().unwrap();
        if kind != "GET_STATUS" {
            self.asked.lock().unwrap().push(v.clone());
        }
        let mut s = self.state.lock().unwrap();
        if to == "receiver-0" {
            match kind {
                "LAUNCH" => {
                    assert_eq!(v["appId"], "CC1AD845");
                    s.launches += 1;
                    (s.app, s.tape, s.idle) = (Some(("CC1AD845", format!("s-{}", s.launches))), None, None);
                }
                "SET_VOLUME" => s.volume = v["volume"]["level"].as_f64().unwrap_or(s.volume),
                "STOP" => {
                    assert_eq!(v["sessionId"].as_str(), s.app.as_ref().map(|a| a.1.as_str()));
                    (s.app, s.tape) = (None, None);
                }
                "GET_STATUS" => {}
                k => panic!("{k}"),
            }
            return Stick::device(&s);
        }
        assert_eq!(to, TO);
        if kind == "GET_STATUS" {
            return Stick::media(&s, true);
        }
        if kind == "LOAD" || kind == "QUEUE_LOAD" {
            s.items = if kind == "LOAD" { vec![v.clone()] } else { v["items"].as_array().unwrap().clone() };
            let ms = (v["currentTime"].as_f64().unwrap() * 1000.) as u64;
            if !Stick::begin(&mut s, v["startIndex"].as_u64().unwrap_or(0) as usize, ms) {
                s.idle = Some("ERROR");
                return json!({"type": "LOAD_FAILED"});
            }
            return Stick::media(&s, true);
        }
        if v["mediaSessionId"] != s.session || s.tape.is_none() || s.idle.is_some() {
            return json!({"type": "INVALID_PLAYER_STATE"});
        }
        let now = Instant::now();
        match kind {
            "PLAY" => s.tape.as_mut().unwrap().since = Some(now),
            "PAUSE" => s.tape.as_mut().unwrap().hold(),
            "SEEK" => {
                let t = s.tape.as_mut().unwrap();
                (t.ms, t.since) = ((v["currentTime"].as_f64().unwrap() * 1000.) as u64, t.since.map(|_| now));
            }
            "EDIT_TRACKS_INFO" => s.tracks = v["activeTrackIds"].clone(),
            "QUEUE_UPDATE" => {
                let n = (s.at as i64 + v["jump"].as_i64().unwrap()) as usize;
                Stick::begin(&mut s, n, 0);
                return Stick::media(&s, true);
            }
            k => panic!("{k}"),
        }
        Stick::media(&s, false)
    }
}

/// Says over mDNS that there is a Chromecast, and an Apple TV of today: first only their names, the rest to whoever asks for it.
fn responder(u: UdpSocket, over: Arc<AtomicBool>, port: u16) {
    u.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    let name = |s: &str| {
        let mut b = vec![];
        s.split('/').for_each(|p| {
            b.push(p.len() as u8);
            b.extend(p.bytes());
        });
        b
    };
    let record = |name: &[u8], kind: u16, d: &[u8]| [name, &kind.to_be_bytes(), &[0, 1, 0, 0, 0, 120], &(d.len() as u16).to_be_bytes(), d].concat();
    let txt = |l: &[&str]| l.iter().flat_map(|t| [&[t.len() as u8][..], t.as_bytes()].concat()).collect::<Vec<u8>>();
    let head = |n: u8| vec![0, 0, 0x84, 0, 0, 0, 0, n, 0, 0, 0, 0];
    let cast = [name("_googlecast/_tcp/local"), vec![0]].concat();
    let air = [name("_airplay/_tcp/local"), vec![0]].concat();
    let one = [name("Chromecast-k1"), cast.clone()].concat();
    let two = [name("Study v1.0"), air.clone()].concat();
    // The service stands at 12, right behind the head, so its instance can point there.
    let mut first = head(1);
    first.extend(record(&cast, 12, &[name("Chromecast-k1"), vec![0xc0, 12]].concat()));
    let mut apple = head(1);
    apple.extend(record(&air, 12, &two));
    let host = [name("k1/local"), vec![0]].concat();
    let mut rest = head(3);
    rest.extend(record(&one, 33, &[&[0, 0, 0, 0][..], &port.to_be_bytes(), &host].concat()));
    rest.extend(record(&one, 16, &txt(&["id=k1", "md=Chromecast Ultra", "fn=Küche", "ca=4101"])));
    rest.extend(record(&host, 1, &[127, 0, 0, 1]));
    let mut study = head(2);
    study.extend(record(&two, 33, &[&[0, 0, 0, 0][..], &7000u16.to_be_bytes(), &host].concat()));
    study.extend(record(&two, 16, &txt(&["deviceid=00:11:22:33:44:55", "features=0x5A7FFFF7,0x1E", "flags=0x244", "model=AppleTV6,2"])));
    std::thread::spawn(move || {
        let mut b = [0; 2000];
        while !over.load(SeqCst) {
            let Ok((n, from)) = u.recv_from(&mut b) else { continue };
            let q = &b[..n];
            let has = |x: &[u8], kind: u16| q.windows(x.len() + 2).any(|w| w[..x.len()] == *x && w[x.len()..] == kind.to_be_bytes());
            assert!(has(&cast, 12) && has(&air, 12));
            let mut say = vec![&first, &apple];
            if has(&one, 33) && has(&one, 16) {
                say.push(&rest);
            }
            if has(&two, 33) {
                say.push(&study);
            }
            say.into_iter().for_each(|p| drop(u.send_to(p, from)));
        }
    });
}

// ---- AirPlay, the first one

pub struct Apple {
    pub port: u16,
    pub tape: Mutex<Option<Tape>>,
    pub asked: Mutex<Vec<String>>,
    pub lines: AtomicUsize,
    over: Arc<AtomicBool>,
}
impl Drop for Apple {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
    }
}
impl Apple {
    pub fn new() -> Arc<Apple> {
        let over = Arc::new(AtomicBool::new(false));
        let slot: Arc<OnceLock<std::sync::Weak<Apple>>> = Arc::default();
        let s = slot.clone();
        let port = listen(over.clone(), move |c| {
            if let Some(t) = s.get().and_then(|t| t.upgrade()) {
                t.serve(c);
            }
        });
        let a = Arc::new(Apple { port, tape: Mutex::default(), asked: Mutex::default(), lines: AtomicUsize::new(0), over });
        let _ = slot.set(Arc::downgrade(&a));
        a
    }
    pub fn screen(&self, apple: bool) -> Screen {
        Screen {
            id: "a1".into(),
            way: Way::Airplay,
            name: "Study".into(),
            maker: String::new(),
            model: "AppleTV2,1".into(),
            at: (HERE, self.port).into(),
            page: String::new(),
            sound_only: false,
            apple,
        }
    }
    fn serve(&self, c: TcpStream) {
        self.lines.fetch_add(1, SeqCst);
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut r = BufReader::new(c.try_clone().unwrap());
        while let Some((m, path, _, body)) = question(&mut r) {
            if m == "POST" {
                self.asked.lock().unwrap().push(format!("{path} {body}"));
            }
            let mut t = self.tape.lock().unwrap();
            let (at, value) = path.split_once('?').unwrap_or((&path, ""));
            let value: f64 = value.split('=').nth(1).and_then(|v| v.parse().ok()).unwrap_or(0.);
            let mut b = String::new();
            match at {
                "/server-info" => b = "<plist/>".into(),
                "/play" => {
                    let u = body.lines().find_map(|l| l.strip_prefix("Content-Location: ")).unwrap();
                    let part: f64 = body.lines().find_map(|l| l.strip_prefix("Start-Position: ")).unwrap().parse().unwrap();
                    *t = Some(Tape::new(u, (long(u) as f64 * part) as u64, long(u)));
                }
                "/rate" if value == 0. => t.as_mut().unwrap().hold(),
                "/rate" => t.as_mut().unwrap().since = Some(Instant::now()),
                "/scrub" => {
                    let t = t.as_mut().unwrap();
                    (t.ms, t.since) = ((value * 1000.) as u64, t.since.map(|_| Instant::now()));
                }
                "/stop" => *t = None,
                "/playback-info" => {
                    if t.as_ref().is_some_and(|t| t.over()) {
                        *t = None;
                    }
                    b = t.as_ref().map_or("<plist version=\"1.0\"><dict/></plist>".into(), |t| {
                        format!(
                            "<plist version=\"1.0\"><dict><key>duration</key><real>{}</real><key>position</key><real>{}</real><key>rate</key><real>{}</real></dict></plist>",
                            t.length as f64 / 1000.,
                            t.at() as f64 / 1000.,
                            t.since.is_some() as u8
                        )
                    });
                }
                _ => panic!("{path}"),
            }
            drop(t);
            if write!(&c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{b}", b.len()).is_err() {
                return;
            }
        }
    }
}
