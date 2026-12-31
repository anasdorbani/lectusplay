//! A film that is not on the disk: Home itself gives it, from an address of this computer.

use std::io::{self, BufRead, BufReader, Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

const HERE: &str = "http://127.0.0.1:";
const PATIENCE: Duration = Duration::from_secs(20);

pub(crate) fn net(p: &Path) -> Option<&str> {
    p.to_str().filter(|p| p.starts_with(HERE))
}
/// Whether there is something to read.
pub(crate) fn there(p: &Path) -> bool {
    net(p).is_some() || p.is_file()
}

pub(crate) trait Film: Read + Seek {}
impl<T: Read + Seek> Film for T {}
pub(crate) fn open(p: &Path) -> io::Result<Box<dyn Film>> {
    Ok(match net(p) {
        Some(url) => Box::new(Net { url: url.into(), at: 0, now: None }),
        None => Box::new(std::fs::File::open(p)?),
    })
}

/// One short question for each place that is read.
struct Net {
    url: String,
    at: u64,
    now: Option<BufReader<TcpStream>>,
}
impl Net {
    fn ask(&self) -> io::Result<BufReader<TcpStream>> {
        let strange = || Error::from(ErrorKind::InvalidData);
        let (host, path) = self.url[7..].split_once('/').ok_or_else(strange)?;
        let mut s = TcpStream::connect(host)?;
        s.set_read_timeout(Some(PATIENCE))?;
        s.set_write_timeout(Some(PATIENCE))?;
        s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nRange: bytes={}-\r\nConnection: close\r\n\r\n", self.at).as_bytes())?;
        let mut r = BufReader::new(s);
        let mut head = String::new();
        (&mut r).take(16 << 10).read_line(&mut head)?;
        let code = head.split(' ').nth(1).unwrap_or("").to_string();
        if !(code == "206" || code == "200" && self.at == 0) {
            return Err(strange());
        }
        for _ in 0..100 {
            head.clear();
            if (&mut r).take(16 << 10).read_line(&mut head)? < 3 {
                return Ok(r);
            }
        }
        Err(strange())
    }
}
impl Read for Net {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.now.is_none() {
            self.now = Some(self.ask()?);
        }
        let n = self.now.as_mut().map_or(Ok(0), |r| r.read(b))?;
        self.at += n as u64;
        Ok(n)
    }
}
impl Seek for Net {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => n,
            SeekFrom::Current(n) => self.at.checked_add_signed(n).ok_or(ErrorKind::InvalidInput)?,
            SeekFrom::End(_) => return Err(ErrorKind::Unsupported.into()),
        };
        if at != self.at {
            (self.at, self.now) = (at, None);
        }
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_from_any_place() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/web/f/k", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s);
                let mut from = 0;
                let mut line = String::new();
                while r.read_line(&mut line).is_ok_and(|n| n > 2) {
                    if let Some(x) = line.strip_prefix("Range: bytes=") {
                        from = x.trim().trim_end_matches('-').parse().unwrap();
                    }
                    line.clear();
                }
                let b: Vec<u8> = (0..100).collect();
                let s = r.get_mut();
                let _ = if from < 100 { s.write_all(b"HTTP/1.1 206 x\r\nA: b\r\n\r\n").and_then(|()| s.write_all(&b[from..])) } else { s.write_all(b"HTTP/1.1 416 x\r\n\r\n") };
            }
        });
        let mut f = open(Path::new(&url)).unwrap();
        let mut b = [0; 3];
        f.read_exact(&mut b).unwrap();
        assert_eq!((b, f.stream_position().unwrap()), ([0, 1, 2], 3));
        f.seek(SeekFrom::Start(97)).unwrap();
        f.read_exact(&mut b).unwrap();
        assert_eq!((b, f.read(&mut b).unwrap()), ([97, 98, 99], 0));
        f.seek(SeekFrom::Start(500)).unwrap();
        assert!(f.read(&mut b).is_err());
    }
}
