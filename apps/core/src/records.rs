//! What devices keep together (docs/home.md): records with one winner each, their exact text, and the file they are kept in.
//! apps/home, the server, uses this same file, so that both sides always agree.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// JSON, strict. Names are sorted, so equal things have equal texts.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// As it was written.
    Number(String),
    Text(String),
    List(Vec<Json>),
    Map(BTreeMap<String, Json>),
}

impl Json {
    pub fn read(s: &str) -> Option<Json> {
        let mut p = Reader { s, at: 0 };
        let v = p.value(0)?;
        p.space();
        (p.at == s.len()).then_some(v)
    }
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }
    fn write(&self, to: &mut String) {
        match self {
            Json::Null => to.push_str("null"),
            Json::Bool(b) => to.push_str(if *b { "true" } else { "false" }),
            Json::Number(n) => to.push_str(n),
            Json::Text(s) => quote(s, to),
            Json::List(l) => {
                to.push('[');
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        to.push(',');
                    }
                    v.write(to);
                }
                to.push(']');
            }
            Json::Map(m) => {
                to.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        to.push(',');
                    }
                    quote(k, to);
                    to.push(':');
                    v.write(to);
                }
                to.push('}');
            }
        }
    }
    pub fn get(&self, k: &str) -> Option<&Json> {
        if let Json::Map(m) = self { m.get(k) } else { None }
    }
    /// The text there, or an empty one.
    pub fn str(&self, k: &str) -> &str {
        if let Some(Json::Text(s)) = self.get(k) { s } else { "" }
    }
    pub fn int(&self, k: &str) -> Option<i64> {
        if let Some(Json::Number(n)) = self.get(k) { n.parse().ok() } else { None }
    }
    pub fn yes(&self, k: &str) -> bool {
        matches!(self.get(k), Some(Json::Bool(true)))
    }
    pub fn list(&self, k: &str) -> &[Json] {
        if let Some(Json::List(l)) = self.get(k) { l } else { &[] }
    }
}

/// `map([("name", text("x"))])`
pub fn map<const N: usize>(l: [(&str, Json); N]) -> Json {
    Json::Map(l.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
pub fn text(s: &str) -> Json {
    Json::Text(s.to_string())
}
pub fn number(n: impl ToString) -> Json {
    Json::Number(n.to_string())
}

fn quote(s: &str, to: &mut String) {
    to.push('"');
    for c in s.chars() {
        match c {
            '"' => to.push_str("\\\""),
            '\\' => to.push_str("\\\\"),
            '\n' => to.push_str("\\n"),
            '\r' => to.push_str("\\r"),
            '\t' => to.push_str("\\t"),
            '\u{8}' => to.push_str("\\b"),
            '\u{c}' => to.push_str("\\f"),
            c if c < ' ' => to.push_str(&format!("\\u{:04x}", c as u32)),
            c => to.push(c),
        }
    }
    to.push('"');
}

struct Reader<'a> {
    s: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.at).copied()
    }
    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.s[self.at..].starts_with(w).then(|| {
            self.at += w.len();
            v
        })
    }
    fn is(&mut self, b: u8) -> bool {
        self.space();
        let yes = self.peek() == Some(b);
        self.at += yes as usize;
        yes
    }
    fn value(&mut self, deep: u8) -> Option<Json> {
        self.space();
        if deep > 32 {
            return None;
        }
        match self.peek()? {
            b'n' => self.word("null", Json::Null),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'"' => self.string().map(Json::Text),
            b'[' => {
                self.at += 1;
                let mut l = vec![];
                if self.is(b']') {
                    return Some(Json::List(l));
                }
                loop {
                    l.push(self.value(deep + 1)?);
                    if self.is(b']') {
                        return Some(Json::List(l));
                    }
                    self.is(b',').then_some(())?;
                }
            }
            b'{' => {
                self.at += 1;
                let mut m = BTreeMap::new();
                if self.is(b'}') {
                    return Some(Json::Map(m));
                }
                loop {
                    self.space();
                    let k = self.string()?;
                    self.is(b':').then_some(())?;
                    m.insert(k, self.value(deep + 1)?);
                    if self.is(b'}') {
                        return Some(Json::Map(m));
                    }
                    self.is(b',').then_some(())?;
                }
            }
            b'-' | b'0'..=b'9' => {
                let from = self.at;
                while matches!(self.peek(), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
                    self.at += 1;
                }
                let n = &self.s[from..self.at];
                n.parse::<f64>().ok().filter(|x| x.is_finite()).map(|_| Json::Number(n.to_string()))
            }
            _ => None,
        }
    }
    fn hex(&mut self) -> Option<u32> {
        let h = self.s.get(self.at..self.at + 4)?;
        self.at += 4;
        u32::from_str_radix(h, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        (self.peek()? == b'"').then_some(())?;
        self.at += 1;
        let mut out = String::new();
        loop {
            let from = self.at;
            while !matches!(self.peek()?, b'"' | b'\\' | 0..=31) {
                self.at += 1;
            }
            out.push_str(&self.s[from..self.at]);
            let b = self.peek()?;
            self.at += 1;
            match b {
                b'"' => return Some(out),
                b'\\' => {
                    let e = self.peek()?;
                    self.at += 1;
                    out.push(match e {
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let a = self.hex()?;
                            if (0xd800..0xdc00).contains(&a) && self.s[self.at..].starts_with("\\u") {
                                let back = self.at;
                                self.at += 2;
                                let b = self.hex()?;
                                if (0xdc00..0xe000).contains(&b) {
                                    char::from_u32(0x10000 + ((a - 0xd800) << 10) + (b - 0xdc00))?
                                } else {
                                    self.at = back;
                                    '\u{fffd}'
                                }
                            } else {
                                char::from_u32(a).unwrap_or('\u{fffd}')
                            }
                        }
                        b'"' | b'\\' | b'/' => e as char,
                        _ => return None,
                    });
                }
                _ => return None,
            }
        }
    }
}

/// When it was changed, and the exact text of what it is; none for something removed. The greater one wins, everywhere: the later, then the greater text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Record {
    pub t: i64,
    pub v: Option<String>,
}

impl Record {
    pub fn new(t: i64, v: &Json) -> Record {
        Record { t, v: (*v != Json::Null).then(|| v.text()) }
    }
    /// `{"k":...,"t":...,"v":...}`, with `more` before the end.
    pub fn line(&self, k: &str, more: &str) -> String {
        let mut s = String::from("{\"k\":");
        quote(k, &mut s);
        s.push_str(&format!(",\"t\":{},\"v\":{}{more}}}", self.t, self.v.as_deref().unwrap_or("null")));
        s
    }
    /// The other way round.
    pub fn of(j: &Json) -> Option<(String, Record)> {
        Some((j.str("k").to_string(), Record::new(j.int("t")?, j.get("v")?)))
    }
}

/// A file of lines that only grows, until it is written anew without what no longer counts. What was added is on the disk when `add` returns; a line cut off by a power failure is left out when it is read.
pub struct Log {
    path: PathBuf,
    file: File,
    bytes: u64,
    /// Its size when it was last written anew.
    small: u64,
}

fn private(o: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(o, 0o600);
    o
}

impl Log {
    pub fn open(path: &Path) -> io::Result<(Log, Vec<Json>)> {
        let mut l = vec![];
        Ok((Log::each(path, &mut |j| l.push(j))?, l))
    }
    /// Gives one line after the other, so that a large file is never in memory as a whole.
    pub fn each(path: &Path, give: &mut dyn FnMut(Json)) -> io::Result<Log> {
        let file = private(OpenOptions::new().read(true).append(true).create(true)).open(path)?;
        let (mut from, mut line) = (io::BufReader::new(file), vec![]);
        loop {
            line.clear();
            if io::BufRead::read_until(&mut from, b'\n', &mut line)? == 0 {
                break;
            }
            let whole = line.pop_if(|b| *b == b'\n').is_some();
            if let Some(j) = std::str::from_utf8(&line).ok().and_then(Json::read) {
                give(j);
            }
            if !whole {
                from.get_mut().write_all(b"\n")?;
                break;
            }
        }
        let mut file = from.into_inner();
        let bytes = file.seek(SeekFrom::End(0))?;
        Ok(Log { path: path.into(), file, bytes, small: 0 })
    }

    pub fn add(&mut self, lines: &str) -> io::Result<()> {
        if lines.is_empty() {
            return Ok(());
        }
        let r = self.file.write_all(lines.as_bytes()).and_then(|_| self.file.sync_data());
        match r {
            Ok(()) => self.bytes += lines.len() as u64,
            // A full disk: nothing of it counts.
            Err(_) => drop(self.file.set_len(self.bytes)),
        }
        r
    }

    /// Most of it no longer counts.
    pub fn long(&self) -> bool {
        self.bytes > 2 * self.small + (1 << 20)
    }

    /// Written beside and then renamed, so that a stop in the middle leaves the old one.
    pub fn anew(&mut self, lines: &str) -> io::Result<()> {
        let part = self.path.with_extension("part");
        let _ = fs::remove_file(&part);
        let mut f = private(OpenOptions::new().append(true).create_new(true)).open(&part)?;
        f.write_all(lines.as_bytes())?;
        f.sync_all()?;
        fs::rename(&part, &self.path)?;
        #[cfg(unix)]
        if let Some(d) = self.path.parent() {
            let _ = File::open(d).and_then(|d| d.sync_all());
        }
        (self.file, self.bytes, self.small) = (f, lines.len() as u64, lines.len() as u64);
        Ok(())
    }
}

/// Minutes of a day long ago, `used|<who>|<date>|<device>` and `more|<who>|<date>`: nobody keeps them after seven days, nor what is no day at all.
pub fn is_over(k: &str, now: i64) -> bool {
    let mut p = k.split('|');
    if !matches!(p.next(), Some("used" | "more")) {
        return false;
    }
    let n: Vec<i64> = p.nth(1).unwrap_or("").split('-').map_while(|x| x.parse().ok()).collect();
    let [y, m @ 1..=12, d @ 1..=31] = n[..] else { return true };
    // Days since 1970, years that begin in March.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let day = y.saturating_mul(365) + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + d - 1 - 719_468;
    now.div_euclid(86_400_000) - day > 7
}

#[cfg(test)]
mod tests {
    use super::*;

    fn examples() -> Json {
        Json::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../home/tests/vectors.json"))).unwrap()
    }

    #[test]
    fn the_examples_hold() {
        let e = examples();
        for x in e.list("text") {
            assert_eq!(x.get("v").unwrap().text(), x.str("text"));
        }
        assert!(e.list("merge").len() > 9);
        for x in e.list("merge") {
            let r = |k| {
                let r = x.get(k).unwrap();
                Record::new(r.int("t").unwrap(), r.get("v").unwrap())
            };
            let who = match r("a").cmp(&r("b")) {
                std::cmp::Ordering::Less => "b",
                std::cmp::Ordering::Equal => "same",
                std::cmp::Ordering::Greater => "a",
            };
            assert_eq!(who, x.str("winner"), "{}", x.str("about"));
        }
        assert!(e.list("over").len() > 8);
        for x in e.list("over") {
            assert_eq!(is_over(x.str("key"), x.int("now").unwrap()), x.yes("over"), "{}", x.str("key"));
        }
        for x in e.list("records") {
            let (k, r) = Record::of(x).unwrap();
            assert_eq!(Record::of(&Json::read(&r.line(&k, ",\"r\":1")).unwrap()).unwrap(), (k, r));
        }
    }

    #[test]
    fn only_json_is_json() {
        for s in ["", "{", "{\"a\"}", "[1,]", "{\"a\":1,}", "tru", "\"a", "\"\\x\"", "1 2", "--1", "\"\\u12\"", "\"\\u00é\"", "NaN", "\"a\nb\"", &"[".repeat(99)] {
            assert_eq!(Json::read(s), None, "{s}");
        }
        assert_eq!(Json::read(" [\"\\ud83c\\udfac\\ud83c\", -1.50] ").unwrap().text(), "[\"🎬\u{fffd}\",-1.50]");
    }

    #[test]
    fn a_power_failure_costs_no_more_than_the_last_line() {
        let dir = std::env::temp_dir().join(format!("lp-log-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.jsonl");
        let _ = fs::remove_file(&p);
        let (mut l, was) = Log::open(&p).unwrap();
        assert!(was.is_empty());
        l.add("{\"a\":1}\n{\"a\":2}\n").unwrap();
        l.add("{\"a\":3").unwrap(); // cut off
        let (mut l, was) = Log::open(&p).unwrap();
        assert_eq!(was.len(), 2);
        l.add("{\"a\":4}\n").unwrap();
        let (mut l, was) = Log::open(&p).unwrap();
        assert_eq!(was.iter().map(|j| j.int("a").unwrap()).collect::<Vec<_>>(), [1, 2, 4]);
        l.anew("{\"a\":9}\n").unwrap();
        l.add("{\"a\":10}\n").unwrap();
        let (_, was) = Log::open(&p).unwrap();
        assert_eq!(was.iter().map(|j| j.int("a").unwrap()).collect::<Vec<_>>(), [9, 10]);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::MetadataExt::mode(&fs::metadata(&p).unwrap()) & 0o777, 0o600);
        fs::remove_dir_all(&dir).unwrap();
    }
}
