//! Lists and guides in a file, so that a start does not have to ask the service again. A form of its own: a few letters and a version, numbers in as few bytes as they need,
//! all words in one piece, and a sum over everything at the end. Whatever is not exactly as it was written is an error, and room is only made for what really comes.

use crate::catalog::hash_on;
use crate::lists::{Entry, Span};
use crate::{Category, Headers, Kind, List, PlaylistEpisode, Programme, names};
use std::collections::HashMap;
use std::io::{self, BufRead, ErrorKind, Read, Write};

/// Raised whenever the form changes.
const VERSION: u8 = 1;
const LIST: [u8; 4] = [b'S', b'T', b'L', VERSION];
const GUIDE: [u8; 4] = [b'S', b'T', b'G', VERSION];

struct Out<W: Write> {
    w: io::BufWriter<W>,
    sum: u64,
}

impl<W: Write> Out<W> {
    fn new(w: W, head: [u8; 4]) -> io::Result<Self> {
        let mut o = Out { w: io::BufWriter::with_capacity(1 << 16, w), sum: hash_on(0, b"") };
        o.bytes(&head)?;
        Ok(o)
    }
    fn bytes(&mut self, b: &[u8]) -> io::Result<()> {
        self.sum = hash_on(self.sum, b);
        self.w.write_all(b)
    }
    fn n(&mut self, mut n: u64) -> io::Result<()> {
        let (mut b, mut i) = ([0; 10], 0);
        while n > 127 {
            b[i] = n as u8 | 128;
            n >>= 7;
            i += 1;
        }
        b[i] = n as u8;
        self.bytes(&b[..=i])
    }
    /// One that may be below zero.
    fn i(&mut self, n: i64) -> io::Result<()> {
        self.n((n << 1 ^ n >> 63) as u64)
    }
    fn s(&mut self, s: &str) -> io::Result<()> {
        self.n(s.len() as u64)?;
        self.bytes(s.as_bytes())
    }
    fn done(mut self) -> io::Result<()> {
        self.w.write_all(&self.sum.to_le_bytes())?;
        self.w.flush()
    }
}

fn bad() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "damaged, or from another version")
}

struct In<R> {
    r: R,
    sum: u64,
}

impl<R: BufRead> In<R> {
    fn new(r: R, head: [u8; 4]) -> io::Result<Self> {
        let mut i = In { r, sum: hash_on(0, b"") };
        for h in head {
            if i.byte()? != h {
                return Err(bad());
            }
        }
        Ok(i)
    }
    fn byte(&mut self) -> io::Result<u8> {
        let b = *self.r.fill_buf()?.first().ok_or(ErrorKind::UnexpectedEof)?;
        self.r.consume(1);
        self.sum = hash_on(self.sum, &[b]);
        Ok(b)
    }
    fn n(&mut self) -> io::Result<u64> {
        let mut n = 0;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            n |= ((b & 127) as u64) << shift;
            if b < 128 {
                return Ok(n);
            }
        }
        Err(bad())
    }
    fn i(&mut self) -> io::Result<i64> {
        let n = self.n()?;
        Ok((n >> 1) as i64 ^ -((n & 1) as i64))
    }
    /// A number that must fit.
    fn small<T: TryFrom<u64>>(&mut self) -> io::Result<T> {
        T::try_from(self.n()?).map_err(|_| bad())
    }
    fn small_i<T: TryFrom<i64>>(&mut self) -> io::Result<T> {
        T::try_from(self.i()?).map_err(|_| bad())
    }
    fn yes(&mut self) -> io::Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(bad()),
        }
    }
    fn s(&mut self) -> io::Result<String> {
        let n: u32 = self.small()?;
        let mut b = Vec::with_capacity((n as usize).min(1 << 16));
        (&mut self.r).take(n as u64).read_to_end(&mut b)?;
        if b.len() != n as usize {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        self.sum = hash_on(self.sum, &b);
        b.shrink_to_fit();
        String::from_utf8(b).map_err(|_| bad())
    }
    fn kind(&mut self) -> io::Result<Kind> {
        Ok(match self.byte()? {
            0 => Kind::Live,
            1 => Kind::Movie,
            2 => Kind::Series,
            _ => return Err(bad()),
        })
    }
    fn language(&mut self) -> io::Result<u8> {
        self.byte().and_then(|l| if (l as usize) < names::LANGUAGES.len() { Ok(l) } else { Err(bad()) })
    }
    fn quality(&mut self) -> io::Result<u8> {
        self.byte().and_then(|q| if q <= 4 { Ok(q) } else { Err(bad()) })
    }
    /// Several of something. How many is only believed as they come.
    fn many<T>(&mut self, mut one: impl FnMut(&mut Self) -> io::Result<T>) -> io::Result<Vec<T>> {
        let n: u32 = self.small()?;
        let mut l = Vec::with_capacity((n as usize).min(1024));
        for _ in 0..n {
            l.push(one(self)?);
        }
        l.shrink_to_fit();
        Ok(l)
    }
    fn done(mut self) -> io::Result<()> {
        let mut b = [0; 8];
        self.r.read_exact(&mut b)?;
        if u64::from_le_bytes(b) != self.sum || !self.r.fill_buf()?.is_empty() {
            return Err(bad());
        }
        Ok(())
    }
}

impl List {
    /// Writes everything of the list, for [`List::load`] at the next start.
    pub fn save(&self, w: impl Write) -> io::Result<()> {
        let mut o = Out::new(w, LIST)?;
        o.n(self.complete as u64)?;
        o.s(&self.guide)?;
        o.n(self.cats.len() as u64)?;
        for c in &self.cats {
            o.bytes(&[c.kind as u8, c.language, c.quality, c.adult as u8, c.subtitles as u8])?;
            o.n(c.genres.into())?;
            o.n(c.count.into())?;
            o.s(&c.id)?;
            o.s(&c.name)?;
        }
        o.n(self.wanted.len() as u64)?;
        for (host, h) in &self.wanted {
            o.s(host)?;
            o.s(&h.user_agent)?;
            o.s(&h.referer)?;
        }
        o.n(self.episodes.len() as u64)?;
        for e in &self.episodes {
            o.s(&e.show)?;
            o.i(e.season.into())?;
            o.i(e.number.into())?;
            o.s(&e.id)?;
            o.s(&e.title)?;
            o.s(&e.url)?;
        }
        o.n(self.words.len() as u64)?;
        for w in &self.words {
            o.s(w)?;
        }
        o.s(&self.text)?;
        o.n(self.rows.len() as u64)?;
        for r in &self.rows {
            o.bytes(&[r.kind as u8, r.language, r.quality, r.season, r.adult as u8])?;
            o.bytes(&r.rating.to_bits().to_le_bytes())?;
            for s in [r.xid, r.name, r.icon, r.url, r.about] {
                o.n(s.len.into())?;
                if s.len > 0 {
                    o.n(s.at.into())?;
                }
            }
            for n in [r.genres, r.epg, r.tag, r.ext, r.cat, r.extra.into(), r.archive] {
                o.n(n.into())?;
            }
            for n in [r.added, r.num, r.year.into()] {
                o.i(n.into())?;
            }
        }
        o.done()
    }

    /// Reads what [`List::save`] wrote. Anything damaged, cut short or from another version is an error: ask the service again then.
    pub fn load(service: u16, r: impl BufRead) -> io::Result<List> {
        let mut i = In::new(r, LIST)?;
        let complete = i.yes()?;
        let guide = i.s()?;
        let cats = i.many(|i| {
            let (kind, language, quality, adult, subtitles) = (i.kind()?, i.language()?, i.quality()?, i.yes()?, i.yes()?);
            Ok(Category { service, kind, language, quality, adult, subtitles, genres: i.small()?, count: i.small()?, id: i.s()?, name: i.s()? })
        })?;
        let wanted = i.many(|i| Ok((i.s()?, Headers { user_agent: i.s()?, referer: i.s()? })))?;
        let episodes = i.many(|i| Ok(PlaylistEpisode { show: i.s()?, season: i.small_i()?, number: i.small_i()?, id: i.s()?, title: i.s()?, url: i.s()? }))?;
        let words = i.many(In::s)?;
        if words.first().is_none_or(|w| !w.is_empty()) {
            return Err(bad());
        }
        let text = i.s()?;
        let rows = i.many(|i| {
            let (kind, language, quality, season, adult) = (i.kind()?, i.language()?, i.quality()?, i.byte()?, i.yes()?);
            let rating = f32::from_bits(u32::from_le_bytes([i.byte()?, i.byte()?, i.byte()?, i.byte()?]));
            let mut span = || {
                let len: u32 = i.small()?;
                if len == 0 {
                    return Ok(Span::default());
                }
                let at: u32 = i.small()?;
                let end = at.checked_add(len).ok_or_else(bad)?;
                text.get(at as usize..end as usize).map(|_| Span { at, len }).ok_or_else(bad)
            };
            let (xid, name, icon, url, about) = (span()?, span()?, span()?, span()?, span()?);
            let genres = i.small()?;
            let mut word = || i.small().and_then(|w: u32| if (w as usize) < words.len() { Ok(w) } else { Err(bad()) });
            let (epg, tag, ext, cat) = (word()?, word()?, word()?, word()?);
            let (extra, archive) = (i.small()?, i.small()?);
            if !rating.is_finite() {
                return Err(bad());
            }
            Ok(Entry {
                xid,
                name,
                icon,
                url,
                about,
                genres,
                epg,
                tag,
                ext,
                cat,
                extra,
                archive,
                added: i.small_i()?,
                num: i.small_i()?,
                year: i.small_i()?,
                rating,
                kind,
                language,
                quality,
                season,
                adult,
            })
        })?;
        i.done()?;
        Ok(List { service, cats, rows, text, words, episodes, guide, wanted, complete })
    }
}

/// Writes a guide, for [`load_guide_file`] at the next start.
pub fn save_guide(guide: &[Programme], w: impl Write) -> io::Result<()> {
    let mut o = Out::new(w, GUIDE)?;
    let mut place: HashMap<&str, u64> = HashMap::new();
    let mut channels = Vec::new();
    for p in guide {
        place.entry(&p.channel).or_insert_with(|| {
            channels.push(&p.channel);
            channels.len() as u64 - 1
        });
    }
    o.n(channels.len() as u64)?;
    for c in &channels {
        o.s(c)?;
    }
    o.n(guide.len() as u64)?;
    let mut was = 0i64;
    for p in guide {
        o.n(place[p.channel.as_str()])?;
        // Most begin when the one before ends.
        o.i(p.start.wrapping_sub(was))?;
        o.i(p.stop.wrapping_sub(p.start))?;
        was = p.stop;
        o.s(&p.title)?;
        o.bytes(&[p.text.is_some() as u8])?;
        if let Some(t) = &p.text {
            o.s(t)?;
        }
    }
    o.done()
}

/// Reads what [`save_guide`] wrote. Anything damaged, cut short or from another version is an error.
pub fn load_guide_file(r: impl BufRead) -> io::Result<Vec<Programme>> {
    let mut i = In::new(r, GUIDE)?;
    let channels = i.many(In::s)?;
    let mut was = 0i64;
    let l = i.many(|i| {
        let channel = channels.get(i.small::<u32>()? as usize).ok_or_else(bad)?.clone();
        let start = was.wrapping_add(i.i()?);
        let stop = start.wrapping_add(i.i()?);
        was = stop;
        Ok(Programme { channel, start, stop, title: i.s()?, text: if i.yes()? { Some(i.s()?) } else { None } })
    })?;
    i.done()?;
    Ok(l)
}
