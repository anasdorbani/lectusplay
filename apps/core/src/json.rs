//! Reads JSON one value at a time from a stream, as forgiving as Android's JsonReader set to lenient: services send objects for lists, NaN, single quotes, raw line ends inside words, and worse.

use std::io::{self, BufRead, ErrorKind};

const DEEP: u32 = 100;

/// A piece of JSON that is small enough to hold whole.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    /// As it was written.
    Number(String),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn read(b: impl BufRead) -> io::Result<Json> {
        Reader::new(b).value(0)
    }
    pub fn get(&self, k: &str) -> Option<&Json> {
        // The last one counts, as in org.json.
        if let Json::Object(l) = self { l.iter().rev().find(|x| x.0 == k).map(|x| &x.1) } else { None }
    }
    /// `optString`.
    pub fn text(&self, k: &str) -> String {
        match self.get(k) {
            Some(Json::Text(s) | Json::Number(s)) => s.clone(),
            Some(Json::Bool(b)) => b.to_string(),
            _ => String::new(),
        }
    }
    pub fn int(&self, k: &str, or: i32) -> i32 {
        match self.get(k) {
            Some(Json::Text(s) | Json::Number(s)) => s.trim().parse::<f64>().map_or(or, |x| x as i32),
            _ => or,
        }
    }
}

pub(crate) struct Reader<R> {
    r: R,
    peeked: Option<u8>,
    word: Vec<u8>,
}

fn bad(what: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what.to_string())
}

impl<R: BufRead> Reader<R> {
    pub fn new(r: R) -> Self {
        Reader { r, peeked: None, word: Vec::new() }
    }

    fn next(&mut self) -> io::Result<Option<u8>> {
        if let Some(b) = self.peeked.take() {
            return Ok(Some(b));
        }
        let b = self.r.fill_buf()?.first().copied();
        if b.is_some() {
            self.r.consume(1);
        }
        Ok(b)
    }

    fn must(&mut self) -> io::Result<u8> {
        self.next()?.ok_or_else(|| ErrorKind::UnexpectedEof.into())
    }

    /// The next byte that means something, left where it is.
    pub fn peek(&mut self) -> io::Result<Option<u8>> {
        loop {
            match self.next()? {
                Some(b' ' | b'\t' | b'\n' | b'\r' | 0xef | 0xbb | 0xbf) => {} // the last three: a byte order mark
                Some(b'#') => self.line()?,
                Some(b'/') => match self.must()? {
                    b'/' => self.line()?,
                    b'*' => {
                        let mut was = 0;
                        loop {
                            let b = self.must()?;
                            if was == b'*' && b == b'/' {
                                break;
                            }
                            was = b;
                        }
                    }
                    _ => return Err(bad("not JSON")),
                },
                b => {
                    self.peeked = b;
                    return Ok(b);
                }
            }
        }
    }

    fn line(&mut self) -> io::Result<()> {
        while !matches!(self.next()?, None | Some(b'\n' | b'\r')) {}
        Ok(())
    }

    fn need(&mut self) -> io::Result<u8> {
        self.peek()?.ok_or_else(|| ErrorKind::UnexpectedEof.into())
    }

    /// Goes to the next entry of a list or object that is open; false when it ends here.
    pub fn more(&mut self, first: &mut bool, end: u8) -> io::Result<bool> {
        let mut b = self.need()?;
        if !*first && (b == b',' || b == b';') {
            self.peeked = None;
            b = self.need()?;
        } else if !*first && b != end {
            return Err(bad("no comma"));
        }
        *first = false;
        if b == end {
            self.peeked = None;
            return Ok(false);
        }
        Ok(true)
    }

    pub fn enter(&mut self) {
        self.peeked = None;
    }

    /// The name of an entry, and what stands between it and its value.
    pub fn name(&mut self) -> io::Result<&str> {
        match self.need()? {
            b'"' | b'\'' => self.quoted()?,
            _ => self.bare()?,
        }
        match self.need()? {
            b':' => self.peeked = None,
            b'=' => {
                self.peeked = None;
                let b = self.must()?;
                if b != b'>' {
                    self.peeked = Some(b);
                }
            }
            _ => return Err(bad("no colon")),
        }
        self.said()
    }

    /// The word just read; what is not UTF-8 in it is replaced.
    fn said(&mut self) -> io::Result<&str> {
        if std::str::from_utf8(&self.word).is_err() {
            self.word = String::from_utf8_lossy(&self.word).into_owned().into_bytes();
        }
        std::str::from_utf8(&self.word).map_err(|_| bad("not text"))
    }

    fn quoted(&mut self) -> io::Result<()> {
        let end = self.must()?;
        self.word.clear();
        let mut high: Option<u32> = None;
        loop {
            // Whole stretches at once.
            if self.peeked.is_none() {
                let b = self.r.fill_buf()?;
                if b.is_empty() {
                    return Err(ErrorKind::UnexpectedEof.into());
                }
                let n = b.iter().position(|&x| x == end || x == b'\\').unwrap_or(b.len());
                if n > 0 {
                    if high.take().is_some() {
                        self.word.extend("\u{fffd}".as_bytes());
                    }
                    self.word.extend_from_slice(&b[..n]);
                    self.r.consume(n);
                    if self.word.len() > 16 << 20 {
                        return Err(bad("too long"));
                    }
                    continue;
                }
            }
            let b = self.must()?;
            if b == end {
                if high.is_some() {
                    self.word.extend("\u{fffd}".as_bytes());
                }
                return Ok(());
            }
            let b = self.must()?;
            let c = match b {
                b'u' => {
                    let mut n = 0;
                    for _ in 0..4 {
                        n = n * 16 + (self.must()? as char).to_digit(16).ok_or_else(|| bad("not a letter"))?;
                    }
                    if (0xd800..0xdc00).contains(&n) {
                        if high.replace(n).is_some() {
                            self.word.extend("\u{fffd}".as_bytes());
                        }
                        continue;
                    }
                    if (0xdc00..0xe000).contains(&n) {
                        match high.take() {
                            Some(h) => char::from_u32(0x10000 + ((h - 0xd800) << 10) + (n - 0xdc00)).unwrap_or('\u{fffd}'),
                            None => '\u{fffd}',
                        }
                    } else {
                        char::from_u32(n).unwrap_or('\u{fffd}')
                    }
                }
                b't' => '\t',
                b'b' => '\x08',
                b'n' => '\n',
                b'r' => '\r',
                b'f' => '\x0c',
                x => {
                    if high.take().is_some() {
                        self.word.extend("\u{fffd}".as_bytes());
                    }
                    self.word.push(x);
                    continue;
                }
            };
            if high.take().is_some() {
                self.word.extend("\u{fffd}".as_bytes());
            }
            self.word.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }

    fn bare(&mut self) -> io::Result<()> {
        self.word.clear();
        while let Some(b) = self.next()? {
            if b"/\\;#=:,{}[] \t\r\n\x0c".contains(&b) {
                self.peeked = Some(b);
                break;
            }
            self.word.push(b);
            if self.word.len() > 1 << 20 {
                return Err(bad("too long"));
            }
        }
        if self.word.is_empty() { Err(bad("nothing there")) } else { Ok(()) }
    }

    /// Text, a number, or true and false as "1" and "0"; None for all else, which is passed over.
    pub fn simple(&mut self) -> io::Result<Option<&str>> {
        match self.need()? {
            b'"' | b'\'' => {
                self.quoted()?;
                self.said().map(Some)
            }
            b'[' | b'{' => self.skip(0).map(|_| None),
            b',' | b';' | b']' | b'}' => Ok(None),
            _ => {
                self.bare()?;
                if self.word.eq_ignore_ascii_case(b"null") {
                    return Ok(None);
                }
                if self.word.eq_ignore_ascii_case(b"true") {
                    return Ok(Some("1"));
                }
                if self.word.eq_ignore_ascii_case(b"false") {
                    return Ok(Some("0"));
                }
                self.said().map(Some)
            }
        }
    }

    pub fn skip(&mut self, deep: u32) -> io::Result<()> {
        if deep > DEEP {
            return Err(bad("too deep"));
        }
        let mut first = true;
        match self.need()? {
            b'[' => {
                self.enter();
                while self.more(&mut first, b']')? {
                    self.skip(deep + 1)?;
                }
                Ok(())
            }
            b'{' => {
                self.enter();
                while self.more(&mut first, b'}')? {
                    self.name()?;
                    self.skip(deep + 1)?;
                }
                Ok(())
            }
            _ => self.simple().map(|_| ()),
        }
    }

    fn value(&mut self, deep: u32) -> io::Result<Json> {
        if deep > DEEP {
            return Err(bad("too deep"));
        }
        let mut first = true;
        Ok(match self.need()? {
            b'[' => {
                self.enter();
                let mut l = Vec::new();
                while self.more(&mut first, b']')? {
                    l.push(self.value(deep + 1)?);
                }
                Json::List(l)
            }
            b'{' => {
                self.enter();
                let mut l = Vec::new();
                while self.more(&mut first, b'}')? {
                    let n = self.name()?.to_string();
                    l.push((n, self.value(deep + 1)?));
                }
                Json::Object(l)
            }
            b'"' | b'\'' => {
                self.quoted()?;
                Json::Text(self.said()?.to_string())
            }
            b',' | b';' => Json::Null,
            _ => {
                self.bare()?;
                match self.said()? {
                    "null" => Json::Null,
                    "true" => Json::Bool(true),
                    "false" => Json::Bool(false),
                    x => Json::Number(x.to_string()),
                }
            }
        })
    }
}

/// The wanted fields of one entry of a long list. The room for them is used again for the next.
pub(crate) struct Row {
    want: &'static [&'static str],
    said: Vec<(bool, String)>,
}

impl Row {
    pub fn get(&self, k: &str) -> Option<&str> {
        let i = self.want.iter().position(|x| *x == k)?;
        self.said[i].0.then_some(self.said[i].1.as_str())
    }
}

/// Reads a long list one entry at a time. Some servers send an object of entries instead of a list, or numbers as words.
pub(crate) fn rows(b: impl BufRead, want: &'static [&'static str], mut on: impl FnMut(&Row) -> io::Result<()>) -> io::Result<()> {
    let mut r = Reader::new(b);
    let mut row = Row { want, said: vec![(false, String::new()); want.len()] };
    let list = match r.peek()? {
        Some(b'[') => true,
        Some(b'{') => false,
        _ => return Err(bad("not a list")),
    };
    r.enter();
    let (mut first, end) = (true, if list { b']' } else { b'}' });
    while r.more(&mut first, end)? {
        if !list && r.name()? == "user_info" {
            return Err(bad("not a list"));
        }
        if r.need()? != b'{' {
            r.skip(0)?;
            continue;
        }
        r.enter();
        row.said.iter_mut().for_each(|x| x.0 = false);
        let mut start = true;
        while r.more(&mut start, b'}')? {
            let n = r.name()?;
            let Some(i) = want.iter().position(|x| *x == n) else {
                r.skip(0)?;
                continue;
            };
            if let Some(v) = r.simple()? {
                let x = &mut row.said[i];
                x.0 = true;
                x.1.clear();
                x.1.push_str(v);
            }
        }
        on(&row)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_json() {
        let j = Json::read(&b"\xef\xbb\xbf // hi\n{a:'x\\'y', \"b\":[1,2.0,null,], \"c\"=>NaN; \"d\":\"\\ud83c\\udfac\\ud83c\", 'e':{\"f\":true}}"[..]).unwrap();
        assert_eq!((j.text("a"), j.text("c"), j.text("d")), ("x'y".into(), "NaN".into(), "🎬\u{fffd}".into()));
        assert_eq!(j.get("b"), Some(&Json::List(vec![Json::Number("1".into()), Json::Number("2.0".into()), Json::Null])));
        for cut in ["", "[", "[1", "{\"a\":", "[\"x", "{\"a\":1", "[{\"a\":\"\\u00"] {
            assert!(Json::read(cut.as_bytes()).is_err(), "{cut}");
        }
        assert!(Json::read("[".repeat(100_000).as_bytes()).is_err());
    }
}
