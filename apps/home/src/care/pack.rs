//! One file with everything of a home that cannot be made again (docs/home.md, "A copy of everything"): a line that says what it is, then packed one file after the other, and at the end the sum of all of it.

use crate::keep::hex;
use crate::records::{Json, map, number, text};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

pub const MARK: &[u8] = b"LectusPlay copy 1\n";
/// A line of its own in it is never longer.
const LINE: u64 = 64 << 10;
/// What a copy may hold in all, unpacked.
const MOST: u64 = 8 << 30;

/// What is in a copy: files, and folders with all that lies right in them and ends so.
const FILES: [&str; 16] = [
    "home.jsonl",
    "web-key",
    "own-films",
    "library/settings.json",
    "library/hand.jsonl",
    "library/moved.json",
    "library/converter.json",
    "library/apps.json",
    "record/recordings.jsonl",
    "record/settings.json",
    "away.json",
    "care/hooks.json",
    "care/plugins.json",
    "care/left-out.json",
    "care/keys.json",
    "care/guests.json",
];
const FOLDERS: [(&str, &str); 4] = [("library/pictures/own", ""), ("library/words", ""), ("moving", ".json"), ("care/watched", ".jsonl")];

/// Whether it is one of those: a copy never writes anything else.
pub fn belongs(name: &str) -> bool {
    let plain = |n: &str| !n.is_empty() && n.len() < 200 && !n.starts_with('.') && n.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b));
    FILES.contains(&name) || FOLDERS.iter().any(|(d, end)| name.strip_prefix(d).and_then(|r| r.strip_prefix('/')).is_some_and(|n| plain(n) && n.ends_with(end)))
}
/// Those that are there, by their names.
pub fn all(data: &Path) -> Vec<String> {
    let mut l: Vec<String> = FILES.iter().filter(|f| data.join(f).is_file()).map(|f| f.to_string()).collect();
    for (d, _) in FOLDERS {
        let mut in_it: Vec<String> = fs::read_dir(data.join(d)).into_iter().flatten().flatten().filter_map(|e| Some(format!("{d}/{}", e.file_name().to_str()?))).collect();
        in_it.retain(|n| belongs(n) && data.join(n).is_file());
        in_it.sort();
        l.extend(in_it);
    }
    l
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    /// The number of the home, and its name.
    pub home: String,
    pub name: String,
    /// Of the program whose data it is; "" when that did not say it, as 0.3.0.
    pub version: String,
    pub made: i64,
    /// `week`, `update`, `back`, `hand`.
    pub why: String,
}
impl About {
    fn line(&self) -> String {
        map([("home", text(&self.home)), ("name", text(&self.name)), ("version", text(&self.version)), ("made", number(self.made)), ("why", text(&self.why))]).text() + "\n"
    }
    fn of(j: &Json) -> Option<About> {
        let made = j.int("made")?;
        Some(About { home: j.str("home").into(), name: j.str("name").into(), version: j.str("version").into(), made, why: j.str("why").into() })
    }
}

#[derive(Debug, PartialEq)]
pub enum Bad {
    /// Not whole, or no copy at all.
    Broken,
    /// Of a program that is newer than this one.
    Newer(String),
    Disk(String),
}
impl From<io::Error> for Bad {
    fn from(e: io::Error) -> Bad {
        match e.kind() {
            io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput | io::ErrorKind::UnexpectedEof => Bad::Broken,
            _ => Bad::Disk(e.to_string()),
        }
    }
}

/// A new file nobody else on this computer can read.
pub fn new_file(at: &Path) -> io::Result<File> {
    let _ = fs::remove_file(at);
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(at)
}
/// What was written or renamed in it stays after a power failure.
pub fn settle(dir: &Path) {
    #[cfg(unix)]
    let _ = File::open(dir).and_then(|d| d.sync_all());
    #[cfg(not(unix))]
    let _ = dir;
}

/// Sums up what goes through.
struct Sum<T>(T, Sha256);
impl<W: Write> Write for Sum<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.0.write(b)?;
        self.1.update(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
impl<R: BufRead> BufRead for Sum<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.0.fill_buf()
    }
    fn consume(&mut self, n: usize) {
        if let Ok(b) = self.0.fill_buf() {
            self.1.update(&b[..n]);
        }
        self.0.consume(n);
    }
}
impl<R: BufRead> Read for Sum<R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.fill_buf()?.read(b)?;
        self.consume(n);
        Ok(n)
    }
}

/// `l` are the names in it, and where each one is now.
pub fn write(to: &Path, about: &About, l: &[(String, PathBuf)]) -> io::Result<()> {
    let mut out = BufWriter::new(new_file(to)?);
    out.write_all(MARK)?;
    let mut o = Sum(GzEncoder::new(out, Compression::default()), Sha256::new());
    o.write_all(about.line().as_bytes())?;
    for (name, at) in l {
        // One that went meanwhile was not needed. It may grow while it is read: what it was at first counts.
        let Ok(f) = File::open(at) else { continue };
        let size = f.metadata()?.len();
        o.write_all((map([("file", text(name)), ("size", number(size))]).text() + "\n").as_bytes())?;
        if io::copy(&mut f.take(size), &mut o)? != size {
            return Err(io::Error::other(format!("{name} changed")));
        }
    }
    let sum = hex(&o.1.clone().finalize());
    o.write_all((map([("end", text(&sum))]).text() + "\n").as_bytes())?;
    let out = o.0.finish()?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()
}

fn line(r: &mut impl BufRead) -> Result<Json, Bad> {
    let mut b = vec![];
    r.take(LINE).read_until(b'\n', &mut b)?;
    let whole = b.pop() == Some(b'\n');
    std::str::from_utf8(&b).ok().and_then(Json::read).filter(|_| whole).ok_or(Bad::Broken)
}

/// "0.10.2" as numbers.
fn number_of(v: &str) -> Vec<u32> {
    v.split('.').map(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).collect()
}

type Inside = Sum<BufReader<GzDecoder<BufReader<File>>>>;
fn begin(at: &Path) -> Result<(Inside, About), Bad> {
    let mut f = BufReader::new(File::open(at)?);
    let mut mark = [0; MARK.len()];
    f.read_exact(&mut mark)?;
    if mark != *MARK {
        // The number behind the words is that of the form.
        let n = MARK.len() - 2;
        return Err(if mark[..n] == MARK[..n] { Bad::Newer(String::new()) } else { Bad::Broken });
    }
    let mut r = Sum(BufReader::new(GzDecoder::new(f)), Sha256::new());
    let about = About::of(&line(&mut r)?).ok_or(Bad::Broken)?;
    if number_of(&about.version) > number_of(super::VERSION) { Err(Bad::Newer(about.version)) } else { Ok((r, about)) }
}
/// Only what it says about itself.
pub fn about(at: &Path) -> Result<About, Bad> {
    begin(at).map(|x| x.1)
}

/// Reads all of it. `give` gets each file, and takes what it wants of it. Only when this comes back well was everything as it was written.
pub fn read(at: &Path, give: &mut dyn FnMut(&str, &mut dyn Read) -> io::Result<()>) -> Result<About, Bad> {
    let (mut r, about) = begin(at)?;
    let mut all = 0u64;
    loop {
        // The sum at the end is that of everything before it.
        let sum = hex(&r.1.clone().finalize());
        let j = line(&mut r)?;
        if let Some(n) = j.int("size") {
            let n = u64::try_from(n).map_err(|_| Bad::Broken)?;
            all = all.saturating_add(n);
            if all > MOST {
                return Err(Bad::Broken);
            }
            let mut part = (&mut r).take(n);
            if belongs(j.str("file")) {
                give(j.str("file"), &mut part)?;
            }
            io::copy(&mut part, &mut io::sink())?;
            if part.limit() > 0 {
                return Err(Bad::Broken);
            }
            continue;
        }
        return if j.str("end") == sum && r.read(&mut [0])? == 0 { Ok(about) } else { Err(Bad::Broken) };
    }
}
