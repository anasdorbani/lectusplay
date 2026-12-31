//! Short questions to a screen over HTTP.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// More than any description.
const MOST: usize = 2 << 20;

#[derive(Debug, Default)]
pub struct Answer {
    pub code: u16,
    pub body: Vec<u8>,
}
impl Answer {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A screen, with the connection that is kept when it is wanted.
pub struct Line {
    pub to: SocketAddr,
    pub wait: Duration,
    kept: Option<TcpStream>,
    keep: bool,
}

fn strange(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

impl Line {
    pub fn new(to: SocketAddr, keep: bool) -> Line {
        Line { to, wait: Duration::from_secs(6), kept: None, keep }
    }

    pub fn ask(&mut self, method: &str, path: &str, head: &[(&str, &str)], body: &[u8]) -> io::Result<Answer> {
        // A line break would let a strange description write into the question.
        if path.bytes().any(|b| b <= b' ' || b == 0x7f) || !path.starts_with('/') {
            return Err(strange("a strange path"));
        }
        let mut q = format!("{method} {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: LectusPlay/1.0 UPnP/1.0\r\nContent-Length: {}\r\n", self.to, body.len());
        head.iter().for_each(|(k, v)| q += &format!("{k}: {v}\r\n"));
        q += if self.keep { "\r\n" } else { "Connection: close\r\n\r\n" };
        let q = [q.as_bytes(), body].concat();
        if let Some(s) = self.kept.take()
            && let Ok(a) = self.over(s, &q)
        {
            return Ok(a);
        }
        let s = TcpStream::connect_timeout(&self.to, self.wait.min(Duration::from_secs(4)))?;
        let _ = s.set_nodelay(true);
        self.over(s, &q)
    }

    fn over(&mut self, mut s: TcpStream, q: &[u8]) -> io::Result<Answer> {
        s.set_write_timeout(Some(self.wait))?;
        s.write_all(q)?;
        let until = Instant::now() + self.wait;
        let mut b: Vec<u8> = vec![];
        let mut more = |b: &mut Vec<u8>| -> io::Result<bool> {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            s.set_read_timeout(Some(left))?;
            let mut p = [0; 16 << 10];
            let n = s.read(&mut p)?;
            b.extend_from_slice(&p[..n]);
            if b.len() > MOST { Err(strange("too long")) } else { Ok(n > 0) }
        };
        let (code, from, length, chunked, close) = loop {
            let mut h = [httparse::EMPTY_HEADER; 64];
            let mut r = httparse::Response::new(&mut h);
            match r.parse(&b) {
                // "100 Continue" and its like come before the answer.
                Ok(httparse::Status::Complete(n)) if r.code.is_some_and(|c| c < 200) => {
                    b.drain(..n);
                }
                Ok(httparse::Status::Complete(n)) => {
                    let of = |k: &str| r.headers.iter().find(|h| h.name.eq_ignore_ascii_case(k)).map(|h| String::from_utf8_lossy(h.value).to_ascii_lowercase());
                    let length = of("content-length").and_then(|l| l.trim().parse::<usize>().ok());
                    break (r.code.unwrap_or(0), n, length, of("transfer-encoding").is_some_and(|t| t.contains("chunked")), of("connection").is_some_and(|c| c.contains("close")));
                }
                Ok(httparse::Status::Partial) => {
                    if !more(&mut b)? {
                        return Err(io::ErrorKind::UnexpectedEof.into());
                    }
                }
                Err(_) => return Err(strange("no answer of the web")),
            }
        };
        let mut b = b.split_off(from);
        let mut whole = true;
        let body = if code == 204 || code == 304 {
            vec![]
        } else if chunked {
            loop {
                if let Some(d) = unpack(&b)? {
                    break d;
                }
                if !more(&mut b)? {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
        } else if let Some(n) = length {
            if n > MOST {
                return Err(strange("too long"));
            }
            while b.len() < n {
                if !more(&mut b)? {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
            b.truncate(n);
            b
        } else {
            whole = false;
            while more(&mut b)? {}
            b
        };
        if self.keep && whole && !close {
            self.kept = Some(s);
        }
        Ok(Answer { code, body })
    }
}

/// A body in chunks, once all of it is there.
fn unpack(mut b: &[u8]) -> io::Result<Option<Vec<u8>>> {
    let mut o = vec![];
    loop {
        match httparse::parse_chunk_size(b) {
            Ok(httparse::Status::Complete((_, 0))) => return Ok(Some(o)),
            Ok(httparse::Status::Complete((n, size))) if size <= MOST as u64 => {
                let Some(d) = b.get(n..n + size as usize + 2) else { return Ok(None) };
                o.extend_from_slice(&d[..size as usize]);
                b = &b[n + size as usize + 2..];
            }
            Ok(httparse::Status::Partial) => return Ok(None),
            _ => return Err(strange("strange pieces")),
        }
    }
}
