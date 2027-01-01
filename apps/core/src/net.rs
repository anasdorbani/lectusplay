//! Small web requests over HTTP and HTTPS. Every wait can be stopped from outside within a tenth of a second, and is for one piece of the answer, never for the whole: a long list may take minutes.

use crate::address::Url;
use crate::lists::Headers;
use crate::problem::Problem;
use rustls::pki_types::ServerName;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, mpsc};
use std::time::{Duration, Instant};

/// Stops what it was given to, from any thread and at any time.
#[derive(Clone, Default)]
pub struct Cancel {
    flag: Arc<AtomicBool>,
    parent: Option<Arc<Cancel>>,
}

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed) || self.parent.as_ref().is_some_and(|p| p.is_cancelled())
    }
    /// One that stops with this one, or alone.
    pub(crate) fn child(&self) -> Cancel {
        Cancel { flag: Arc::default(), parent: Some(Arc::new(self.clone())) }
    }
    /// False when it was stopped meanwhile.
    pub(crate) fn sleep(&self, d: Duration) -> bool {
        let end = Instant::now() + d;
        while Instant::now() < end && !self.is_cancelled() {
            std::thread::sleep(TICK.min(d));
        }
        !self.is_cancelled()
    }
}

const TICK: Duration = Duration::from_millis(100);
/// More than any list; whoever sends this much is not sending a list.
const LARGEST: u64 = 400 << 20;

/// Why there is no answer. Never holds an address, as those have the login in them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fail {
    Cancelled,
    /// No such host.
    Unknown,
    Unreachable,
    Silent,
    /// The server was reached and closed the line itself, which is not the same as nobody being there.
    HungUp,
    Refused(u16),
    /// Its certificate is not good, or it speaks no TLS we take.
    Unsafe,
    /// Not something that can be asked, or not an answer.
    Bad,
}

impl Fail {
    pub fn of(e: &io::Error) -> Fail {
        if e.get_ref().is_some_and(|x| x.is::<rustls::Error>()) {
            return Fail::Unsafe;
        }
        match e.kind() {
            ErrorKind::Interrupted => Fail::Cancelled,
            ErrorKind::TimedOut | ErrorKind::WouldBlock => Fail::Silent,
            ErrorKind::InvalidData | ErrorKind::InvalidInput => Fail::Bad,
            _ => Fail::HungUp,
        }
    }
}

pub(crate) struct Ask<'a> {
    pub agent: &'a str,
    pub headers: Option<Headers>,
    pub connect: Duration,
    /// For the answer and for each piece of it.
    pub wait: Duration,
    pub cancel: &'a Cancel,
}

/// A connection whose waits end when they are told to.
struct Line {
    s: TcpStream,
    wait: Duration,
    cancel: Cancel,
}

impl Line {
    fn again<T>(&mut self, mut f: impl FnMut(&mut TcpStream) -> io::Result<T>) -> io::Result<T> {
        let began = Instant::now();
        loop {
            if self.cancel.is_cancelled() {
                // Not ErrorKind::Interrupted yet: whoever reads would only try again.
                return Err(io::Error::other(Stopped));
            }
            match f(&mut self.s) {
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    if began.elapsed() >= self.wait {
                        return Err(ErrorKind::TimedOut.into());
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                r => return r,
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Stopped;
impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("stopped")
    }
}
impl std::error::Error for Stopped {}

impl Read for Line {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.again(|s| s.read(b))
    }
}
impl Write for Line {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.again(|s| s.write(b))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

trait Both: Read + Write + Send {}
impl<T: Read + Write + Send> Both for T {}

static TLS: LazyLock<Option<Arc<rustls::ClientConfig>>> = LazyLock::new(|| {
    #[allow(unused_mut)]
    let mut roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    // For tests with a certificate of their own; a program that is given out does not have this.
    #[cfg(debug_assertions)]
    if let Some(f) = std::env::var_os("LECTUSPLAY_TEST_ROOT") {
        use rustls::pki_types::{CertificateDer, pem::PemObject};
        let _ = CertificateDer::from_pem_file(f).map(|c| roots.add(c));
    }
    let c = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).with_safe_default_protocol_versions().ok()?;
    Some(Arc::new(c.with_root_certificates(roots).with_no_client_auth()))
});

/// Says whether this host, at this address and port, may be asked.
pub type Guard = Arc<dyn Fn(&str, SocketAddr) -> bool + Send + Sync>;

/// Looks the host up and connects, on a thread of its own, since neither can be stopped otherwise.
fn connect(u: &Url, a: &Ask, may: Option<&Guard>) -> Result<TcpStream, Fail> {
    let (host, port, wait, may) = (u.host.clone(), u.port, a.connect, may.cloned());
    let (to, from) = mpsc::channel();
    std::thread::Builder::new()
        .name("connect".into())
        .spawn(move || {
            let l: Vec<SocketAddr> = match (host.as_str(), port).to_socket_addrs() {
                // Looked up once and connected to just that, so that a name cannot lead elsewhere the second time.
                Ok(l) => l.filter(|x| may.as_ref().is_none_or(|m| m(&host, *x))).collect(),
                Err(_) => return to.send(Err(Fail::Unknown)),
            };
            let mut why = Fail::Unknown;
            for x in l {
                match TcpStream::connect_timeout(&x, wait) {
                    Ok(s) => return to.send(Ok(s)),
                    Err(_) => why = Fail::Unreachable,
                }
            }
            to.send(Err(why))
        })
        .map_err(|_| Fail::Unreachable)?;
    let end = Instant::now() + a.connect * 2;
    loop {
        if a.cancel.is_cancelled() {
            return Err(Fail::Cancelled);
        }
        match from.recv_timeout(TICK) {
            Ok(r) => return r,
            Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < end => {}
            Err(_) => return Err(Fail::Unreachable),
        }
    }
}

/// The body of an answer. Fails when less comes than was promised.
pub(crate) struct Body {
    r: BufReader<Box<dyn Both>>,
    how: How,
    sum: u64,
    most: u64,
}
enum How {
    Length(u64),
    /// Left of this chunk; whether one was read before.
    Chunks(u64, bool),
    UntilClosed,
    Done,
}

impl Body {
    fn chunk(&mut self, first: bool) -> io::Result<u64> {
        let mut l = Vec::new();
        for _ in 0..if first { 1 } else { 2 } {
            l.clear();
            (&mut self.r).take(200).read_until(b'\n', &mut l)?;
            if l.last() != Some(&b'\n') {
                return Err(ErrorKind::UnexpectedEof.into());
            }
        }
        let t = String::from_utf8_lossy(&l);
        u64::from_str_radix(t.split(';').next().unwrap_or("").trim(), 16).map_err(|_| ErrorKind::InvalidData.into())
    }
}

impl Read for Body {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() {
            return Ok(0);
        }
        if let How::Chunks(0, was) = self.how {
            let n = self.chunk(!was)?;
            self.how = if n == 0 { How::Done } else { How::Chunks(n, true) };
        }
        let most = match self.how {
            How::Length(0) | How::Done => return Ok(0),
            How::Length(n) | How::Chunks(n, _) => b.len().min(n.min(1 << 30) as usize),
            How::UntilClosed => b.len(),
        };
        let n = match self.r.read(&mut b[..most]) {
            // Closed without a goodbye, which many servers do.
            Err(e) if e.kind() == ErrorKind::UnexpectedEof && matches!(self.how, How::UntilClosed) => 0,
            r => r?,
        };
        if n == 0 && !matches!(self.how, How::UntilClosed) {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        match &mut self.how {
            How::Length(x) | How::Chunks(x, _) => *x -= n as u64,
            _ => {}
        }
        self.sum += n as u64;
        if self.sum > self.most {
            return Err(io::Error::new(ErrorKind::InvalidData, "too large"));
        }
        Ok(n)
    }
}

pub(crate) type Answer = BufReader<Box<dyn Read + Send>>;

/// Asks for something and gives what comes, unpacked. Follows a few redirects.
pub(crate) fn open(url: &str, a: &Ask) -> Result<Answer, Fail> {
    let mut u = Url::parse(url).ok_or(Fail::Bad)?;
    for _ in 0..6 {
        let (code, to, body) = once(&u, a)?;
        if (300..400).contains(&code) && code != 304 {
            u = u.join(&to.ok_or(Fail::Refused(code))?).ok_or(Fail::Bad)?;
            continue;
        }
        if code >= 400 {
            return Err(Fail::Refused(code));
        }
        return unpack(body);
    }
    Err(Fail::Bad)
}

/// Something that is told, or asked with more than an agent: a small text with headers of its own.
pub(crate) struct Post<'a> {
    pub method: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a str,
}

/// All of a short answer and its code, whatever that is. Goes nowhere else, as the headers may hold a key.
pub(crate) fn send(url: &str, a: &Ask, p: &Post, most: u64) -> Result<(u16, Vec<u8>), Fail> {
    send_all(url, a, p, most).map(|(code, _, b)| (code, b))
}
/// The same, and how many seconds to leave the place alone when it says so.
pub(crate) fn send_all(url: &str, a: &Ask, p: &Post, most: u64) -> Result<(u16, Option<u64>, Vec<u8>), Fail> {
    let (code, heads, body) = raw(&Url::parse(url).ok_or(Fail::Bad)?, a, p, "gzip", None)?;
    let mut o = Vec::new();
    unpack(body)?.take(most).read_to_end(&mut o).map_err(|e| if a.cancel.is_cancelled() { Fail::Cancelled } else { Fail::of(&e) })?;
    Ok((code, heads.iter().find(|h| h.0 == "retry-after").and_then(|h| h.1.trim().parse().ok()), o))
}

/// The same as [`send`], and goes after a redirect that stays with the same host.
pub(crate) fn send_on(url: &str, a: &Ask, p: &Post, most: u64) -> Result<(u16, Vec<u8>), Fail> {
    let mut u = Url::parse(url).ok_or(Fail::Bad)?;
    for _ in 0..4 {
        let (code, to, body) = say(&u, a, p)?;
        if let (301..=308, Some(to)) = (code, to) {
            let n = u.join(&to).filter(|n| n.host == u.host && (n.https || !u.https)).ok_or(Fail::Bad)?;
            u = n;
            continue;
        }
        let mut o = Vec::new();
        unpack(body)?.take(most).read_to_end(&mut o).map_err(|e| if a.cancel.is_cancelled() { Fail::Cancelled } else { Fail::of(&e) })?;
        return Ok((code, o));
    }
    Err(Fail::Bad)
}

fn once(u: &Url, a: &Ask) -> Result<(u16, Option<String>, Body), Fail> {
    say(u, a, &Post { method: "GET", headers: &[], body: "" })
}

fn say(u: &Url, a: &Ask, p: &Post) -> Result<(u16, Option<String>, Body), Fail> {
    let (code, l, body) = raw(u, a, p, "gzip", None)?;
    Ok((code, l.into_iter().find(|h| h.0 == "location").map(|h| h.1), body))
}

/// An answer that is passed on as it comes, such as a film to a browser: its code, its headers with small names, and what follows.
pub struct Passed {
    pub code: u16,
    pub headers: Vec<(String, String)>,
    /// Where it came from in the end.
    pub url: String,
    /// Where the address leads for good, when a server said that (301, 308).
    pub stays: Option<String>,
    body: Body,
}
impl Passed {
    pub fn head(&self, name: &str) -> &str {
        self.headers.iter().find(|h| h.0 == name).map_or("", |h| &h.1)
    }
}
impl Read for Passed {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.body.read(b)
    }
}

/// Asks for something to pass it on, and follows a few redirects, but only to where `may` lets it. `headers` are sent only to the place they are for.
/// What goes wrong is said without the address, as there is a login in it.
pub fn pass(url: &str, agent: &str, headers: &[(String, String)], range: &str, may: &Guard, cancel: &Cancel) -> Result<Passed, Problem> {
    let a = Ask { agent, headers: None, connect: Duration::from_secs(10), wait: Duration::from_secs(20), cancel };
    let go = || {
        let mut u = Url::parse(url).ok_or(Fail::Bad)?;
        let first = u.host.clone();
        let (mut stays, mut good) = (None, true);
        for _ in 0..6 {
            let mut l: Vec<(&str, &str)> = if u.host == first { headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect() } else { vec![] };
            if !range.is_empty() {
                l.push(("Range", range));
            }
            let (code, headers, mut body) = raw(&u, &a, &Post { method: "GET", headers: &l, body: "" }, "identity", Some(may))?;
            body.most = u64::MAX;
            if let (301..=308, Some(to)) = (code, headers.iter().find(|h| h.0 == "location")) {
                u = u.join(&to.1).ok_or(Fail::Bad)?;
                good &= matches!(code, 301 | 308);
                if good {
                    stays = Some(u.whole());
                }
                continue;
            }
            return Ok(Passed { code, headers, url: u.whole(), stays, body });
        }
        Err(Fail::Bad)
    };
    go().map_err(|f: Fail| match f {
        Fail::Cancelled => Problem::cancelled(),
        Fail::Refused(n) => Problem::server(format!("The service said {n}."), format!("{n}")),
        Fail::Unsafe => Problem::server("The service has no good certificate.", "Not safe"),
        _ => Problem::server("The service does not answer.", "No answer"),
    })
}

/// Where a playlist's own line leads, from the address it came from.
pub fn joined(from: &str, to: &str) -> Option<String> {
    Some(Url::parse(from)?.join(to)?.whole())
}
/// The host of an address, in small letters, and the port.
pub fn place_of(url: &str) -> Option<(String, u16)> {
    Url::parse(url).map(|u| (u.host, u.port))
}

type Raw = (u16, Vec<(String, String)>, Body);
fn raw(u: &Url, a: &Ask, p: &Post, packed: &str, may: Option<&Guard>) -> Result<Raw, Fail> {
    let s = connect(u, a, may)?;
    let _ = s.set_nodelay(true);
    s.set_read_timeout(Some(TICK)).and(s.set_write_timeout(Some(TICK))).map_err(|_| Fail::Unreachable)?;
    let line = Line { s, wait: a.wait, cancel: a.cancel.clone() };
    let mut s: Box<dyn Both> = if u.https {
        let name = ServerName::try_from(u.host.clone()).map_err(|_| Fail::Bad)?;
        let c = rustls::ClientConnection::new(TLS.clone().ok_or(Fail::Bad)?, name).map_err(|_| Fail::Bad)?;
        Box::new(rustls::StreamOwned::new(c, line))
    } else {
        Box::new(line)
    };
    let fail = |e: io::Error| if a.cancel.is_cancelled() { Fail::Cancelled } else { Fail::of(&e) };
    let h = a.headers.clone().unwrap_or_default();
    let agent = if h.user_agent.is_empty() { a.agent } else { &h.user_agent };
    let clean = |s: &str| s.chars().filter(|c| (' '..='~').contains(c)).collect::<String>();
    let mut q = format!("{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAccept-Encoding: {packed}\r\nConnection: close\r\n", p.method, u.path, u.place(), clean(agent));
    // Two of them, and a server takes the first.
    if !p.headers.iter().any(|h| h.0.eq_ignore_ascii_case("accept")) {
        q += "Accept: */*\r\n";
    }
    if !h.referer.is_empty() {
        q += &format!("Referer: {}\r\n", clean(&h.referer));
    }
    for (k, v) in p.headers {
        q += &format!("{k}: {}\r\n", clean(v));
    }
    if p.method != "GET" {
        q += &format!("Content-Length: {}\r\n", p.body.len());
    }
    q += "\r\n";
    q += p.body;
    s.write_all(q.as_bytes()).and_then(|_| s.flush()).map_err(fail)?;
    let mut r = BufReader::with_capacity(1 << 16, s);
    let mut head = Vec::new();
    loop {
        let from = head.len();
        (&mut r).take(1 << 16).read_until(b'\n', &mut head).map_err(fail)?;
        if head.last() != Some(&b'\n') {
            return Err(if head.starts_with(b"HTTP/") || head.is_empty() { Fail::HungUp } else { Fail::Bad });
        }
        if head.len() > 1 << 17 || !head.starts_with(b"HTTP/") {
            return Err(Fail::Bad);
        }
        if head[from..].iter().all(|b| b"\r\n".contains(b)) {
            // "100 Continue" and the like come before the real one.
            if head.get(9) != Some(&b'1') {
                break;
            }
            head.clear();
        }
    }
    let mut l = [httparse::EMPTY_HEADER; 128];
    let mut answer = httparse::Response::new(&mut l);
    httparse::ParserConfig::default().allow_spaces_after_header_name_in_responses(true).ignore_invalid_headers_in_responses(true).parse_response(&mut answer, &head).map_err(|_| Fail::Bad)?;
    let get = |k: &str| answer.headers.iter().find(|h| h.name.eq_ignore_ascii_case(k)).map(|h| String::from_utf8_lossy(h.value).trim().to_string());
    let code = answer.code.unwrap_or(0);
    let how = if code == 204 || code == 304 {
        How::Done
    } else if get("Transfer-Encoding").is_some_and(|x| x.to_ascii_lowercase().contains("chunked")) {
        How::Chunks(0, false)
    } else {
        get("Content-Length").and_then(|x| x.parse().ok()).map_or(How::UntilClosed, How::Length)
    };
    let all = answer.headers.iter().map(|h| (h.name.to_ascii_lowercase(), String::from_utf8_lossy(h.value).trim().to_string())).collect();
    Ok((code, all, Body { r, how, sum: 0, most: LARGEST }))
}

/// Looks at the bytes: servers forget to say that something is packed, or say so when it is not. Some guides are packed twice.
fn unpack(b: Body) -> Result<Answer, Fail> {
    let mut r: Answer = BufReader::with_capacity(1 << 16, Box::new(b));
    for _ in 0..2 {
        let mut head = [0; 2];
        let mut n = 0;
        while n < 2 {
            match r.read(&mut head[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(e) if n == 0 => return Err(Fail::of(&e)),
                Err(_) => break,
            }
        }
        let whole = io::Cursor::new(head[..n].to_vec()).chain(r);
        if head != [0x1f, 0x8b] {
            return Ok(BufReader::with_capacity(1 << 16, Box::new(whole)));
        }
        r = BufReader::with_capacity(1 << 16, Box::new(flate2::bufread::MultiGzDecoder::new(BufReader::with_capacity(1 << 16, whole))));
    }
    Ok(r)
}

/// A small question to a place outside, whole: the code and what came. Nothing of the address is in the words of a failure.
#[allow(clippy::too_many_arguments)]
pub fn fetch(url: &str, agent: &str, method: &str, headers: &[(&str, &str)], body: &str, seconds: u64, most: u64, cancel: &Cancel) -> Result<(u16, Vec<u8>), Problem> {
    fetch_all(url, agent, method, headers, body, seconds, most, cancel).map(|(code, _, b)| (code, b))
}
/// The same with the headers of the answer, their names small.
#[doc(hidden)]
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn fetch_all(url: &str, agent: &str, method: &str, headers: &[(&str, &str)], body: &str, seconds: u64, most: u64, cancel: &Cancel) -> Result<(u16, Vec<(String, String)>, Vec<u8>), Problem> {
    let ask = Ask { agent, headers: None, connect: Duration::from_secs(10), wait: Duration::from_secs(seconds), cancel };
    let go = || {
        let (code, heads, body) = raw(&Url::parse(url).ok_or(Fail::Bad)?, &ask, &Post { method, headers, body }, "gzip", None)?;
        let mut o = Vec::new();
        unpack(body)?.take(most).read_to_end(&mut o).map_err(|e| if cancel.is_cancelled() { Fail::Cancelled } else { Fail::of(&e) })?;
        Ok((code, heads, o))
    };
    go().map_err(|f| match f {
        Fail::Cancelled => Problem::cancelled(),
        Fail::Unsafe => Problem::server("It could not prove that it is who it says.", "Not safe"),
        Fail::Refused(n) => Problem::server(format!("It answered with error {n}."), format!("Error {n}")),
        Fail::Bad => Problem::server("It gave a strange answer.", "Strange answer"),
        _ => Problem::server("It does not answer.", "No answer"),
    })
}

/// All of a short answer.
pub(crate) fn text(url: &str, a: &Ask, most: u64) -> Result<Vec<u8>, Fail> {
    let mut o = Vec::new();
    open(url, a)?.take(most).read_to_end(&mut o).map_err(|e| if a.cancel.is_cancelled() { Fail::Cancelled } else { Fail::of(&e) })?;
    Ok(o)
}
