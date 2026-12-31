//! One page of a book: its marks taken away, and what is left as paragraphs, headings and pictures.

use crate::reading::{ANCHOR, BOLD, CODE, DOWN, ITALIC, Piece, Run, SMALL, UP};
use crate::xml::{end_of, marks, unescape};
use std::collections::HashMap;

const PIECES: usize = 40_000;
const DEEPEST: usize = 200;

/// The little of a style sheet that changes the sense: slanted, bold, in the middle, hidden.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    on: u8,
    off: u8,
    side: Option<&'static str>,
    hidden: bool,
}
impl Look {
    /// With what comes later and counts more.
    fn and(self, o: Look) -> Look {
        Look { on: self.on & !o.off | o.on, off: self.off & !o.on | o.off, side: o.side.or(self.side), hidden: self.hidden || o.hidden }
    }
    fn of(says: &str) -> Look {
        let mut l = Look::default();
        for (k, v) in says.split(';').filter_map(|d| d.split_once(':')) {
            let (k, v) = (k.trim().to_lowercase(), v.trim().trim_end_matches("!important").trim().to_lowercase());
            let mut set = |bit: u8, yes: bool| if yes { l.on |= bit } else { l.off |= bit };
            match (k.as_str(), v.as_str()) {
                ("font-style", v) => set(ITALIC, v == "italic" || v == "oblique"),
                ("font-weight", v) => set(BOLD, v == "bold" || v == "bolder" || v.parse::<u32>().is_ok_and(|n| n >= 600)),
                ("font-variant", "small-caps") => set(SMALL, true),
                ("vertical-align", "super") => set(UP, true),
                ("vertical-align", "sub") => set(DOWN, true),
                ("text-align", "center") => l.side = Some("center"),
                ("text-align", "right" | "end") => l.side = Some("right"),
                ("text-align", _) => l.side = Some(""),
                ("display", "none") | ("visibility", "hidden") => l.hidden = true,
                _ => {}
            }
        }
        l
    }
    /// What a tag means by itself.
    fn tag(name: &str) -> Look {
        let on = match name {
            "b" | "strong" | "th" | "dt" => BOLD,
            "i" | "em" | "cite" | "dfn" | "var" => ITALIC,
            "sup" => UP,
            "sub" => DOWN,
            "code" | "kbd" | "samp" | "tt" | "pre" => CODE,
            _ => 0,
        };
        Look { on, side: (name == "center").then_some("center"), hidden: HIDDEN.contains(&name), ..Look::default() }
    }
}

/// By "tag", ".class" and "tag.class"; longer rules do not count.
pub type Sheet = HashMap<String, Look>;
pub fn sheet(css: &str, to: &mut Sheet) {
    let (mut s, mut rest) = (String::new(), css);
    while let Some((a, b)) = rest.split_once("/*") {
        s.push_str(a);
        rest = b.split_once("*/").map_or("", |x| x.1);
    }
    s.push_str(rest);
    let mut rest = s.as_str();
    while let Some((names, r)) = rest.split_once('{') {
        let names = names.rsplit([';', '}']).next().unwrap_or("").trim();
        if names.starts_with('@') {
            // For paper, for certain devices, a font: all of it is left out.
            let mut deep = 1;
            let end = r.char_indices().find(|(_, c)| {
                deep += (*c == '{') as i32 - (*c == '}') as i32;
                deep == 0
            });
            rest = end.map_or("", |(i, _)| &r[i + 1..]);
            continue;
        }
        let (says, r) = r.split_once('}').unwrap_or((r, ""));
        rest = r;
        let l = Look::of(says);
        if l == Look::default() {
            continue;
        }
        for n in names.split(',').map(|n| n.trim().to_lowercase()) {
            if !n.is_empty() && !n.contains([' ', '>', ':', '#', '[', '+', '~', '*']) && to.len() < 5000 {
                let had = to.get(&n).copied().unwrap_or_default();
                to.insert(n, had.and(l));
            }
        }
    }
}

const HEADS: [&str; 6] = ["h1", "h2", "h3", "h4", "h5", "h6"];
/// What begins a line of its own.
const BLOCKS: &str = " p div section article aside header footer figure figcaption blockquote ul ol li dl dt dd table tbody thead tr pre center hgroup main nav address body h1 h2 h3 h4 h5 h6 ";
fn is_block(name: &str) -> bool {
    BLOCKS.contains(&format!(" {name} "))
}
const EMPTY: [&str; 9] = ["br", "hr", "img", "image", "link", "meta", "input", "col", "wbr"];
/// Nothing in these is for reading; "rt" is how a sign is said.
const HIDDEN: [&str; 9] = ["head", "script", "style", "title", "rt", "rp", "audio", "video", "template"];

/// Where a link or a picture leads, seen from this page.
type Leads<'a> = &'a dyn Fn(&str) -> Option<(u32, String)>;

struct Open {
    name: String,
    look: Look,
    to: Option<(u32, String)>,
    /// How many points a list with numbers has had.
    count: u32,
}
pub struct Page<'a> {
    looks: &'a Sheet,
    leads: Leads<'a>,
    file: &'a dyn Fn(&str) -> String,
    out: Vec<Piece>,
    now: Piece,
    ids: Vec<String>,
    open: Vec<Open>,
    /// What stands before the next line, when a point of a list has just begun.
    mark: String,
}

impl<'a> Page<'a> {
    pub fn new(looks: &'a Sheet, leads: Leads<'a>, file: &'a dyn Fn(&str) -> String) -> Page<'a> {
        Page { looks, leads, file, out: vec![], now: Piece::default(), ids: vec![], open: vec![], mark: String::new() }
    }

    pub fn read(mut self, s: &str) -> Vec<Piece> {
        let mut rest = s;
        while let Some(i) = rest.find('<') {
            self.text(&rest[..i]);
            rest = &rest[i..];
            if let Some(r) = rest.strip_prefix("<!--") {
                rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
                rest = r.find("]]>").map_or("", |e| &r[e + 3..]);
            } else if rest.starts_with("<?") || rest.starts_with("<!") {
                rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
            } else if let Some(r) = rest.strip_prefix("</") {
                let Some(e) = r.find('>') else { break };
                self.close(r[..e].trim().rsplit(':').next().unwrap_or("").to_lowercase().as_str());
                rest = &r[e + 1..];
            } else {
                let r = &rest[1..];
                let Some(e) = end_of(r).filter(|_| r.starts_with(char::is_alphabetic)) else {
                    self.text("<");
                    rest = r;
                    continue;
                };
                let (tag, single) = r[..e].strip_suffix('/').map_or((&r[..e], false), |t| (t, true));
                let cut = tag.find(char::is_whitespace).unwrap_or(tag.len());
                let name = tag[..cut].rsplit(':').next().unwrap_or("").to_lowercase();
                rest = &r[e + 1..];
                self.begin(&name, &marks(&tag[cut..]), single);
                // What stands in these is no page: a "<" there means something else.
                if !single && matches!(name.as_str(), "script" | "style") {
                    rest = rest.find("</").map_or("", |e| &rest[e..]);
                }
            }
            if self.out.len() >= PIECES {
                break;
            }
        }
        if !rest.contains('<') {
            self.text(rest);
        }
        self.cut();
        if let Some(l) = self.out.last_mut() {
            l.ids.append(&mut self.ids);
        }
        self.out
    }

    fn look(&self) -> Look {
        self.open.last().map_or(Look::default(), |o| o.look)
    }
    fn is_in(&self, name: &str) -> bool {
        self.open.iter().any(|o| o.name == name)
    }

    fn begin(&mut self, name: &str, m: &[(String, String)], single: bool) {
        let mark = |k: &str| m.iter().find(|x| x.0 == k).map_or("", |x| x.1.as_str());
        if is_block(name) {
            self.cut();
            // Nobody closed it.
            if self.open.last().is_some_and(|o| o.name == "p") {
                self.open.pop();
            }
        }
        for id in [mark("id"), if name == "a" { mark("name") } else { "" }] {
            if !id.is_empty() && id.len() <= ANCHOR && !self.ids.iter().any(|i| i == id) {
                self.ids.push(id.into());
            }
        }
        let mut look = Look { on: self.look().on, side: self.look().side, hidden: self.look().hidden, off: 0 }.and(Look::tag(name));
        let classes: Vec<String> = mark("class").split_whitespace().map(|c| c.to_lowercase()).collect();
        for rule in std::iter::once(name.to_string()).chain(classes.iter().map(|c| format!(".{c}"))).chain(classes.iter().map(|c| format!("{name}.{c}"))) {
            if let Some(l) = self.looks.get(&rule) {
                look = look.and(*l);
            }
        }
        look = look.and(Look::of(mark("style")));
        match mark("align") {
            "center" => look.side = Some("center"),
            "right" => look.side = Some("right"),
            _ => {}
        }
        if look.hidden && EMPTY.contains(&name) {
            return;
        }
        match name {
            "br" if self.now.kind.is_empty() => {}
            "br" => self.put("\n"),
            "hr" => {
                self.cut();
                self.push(Piece { kind: "hr", ..Piece::default() });
            }
            "img" | "image" => {
                let alt = mark("alt").trim();
                let href = m.iter().find(|x| x.0 == "href" || x.0.ends_with(":href")).map_or("", |x| x.1.as_str());
                let src = if name == "img" { mark("src") } else { href };
                // A letter that was drawn.
                if !alt.is_empty() && alt.chars().count() <= 2 && self.is_in("p") {
                    self.text(alt);
                } else if !src.is_empty() && !src.contains(':') {
                    self.cut();
                    let src = (self.file)(src);
                    self.push(Piece { kind: "img", src, ..Piece::default() });
                }
            }
            "td" | "th" if self.now.text.iter().any(|r| !r.t.trim().is_empty()) => self.put("\u{2003}"),
            "li" => {
                let list = self.open.iter_mut().rev().find(|o| o.name == "ol" || o.name == "ul");
                self.mark = match list {
                    Some(o) if o.name == "ol" => {
                        o.count += 1;
                        format!("{}.", mark("value").parse().unwrap_or(o.count))
                    }
                    _ => "•".into(),
                };
            }
            _ => {}
        }
        if single || EMPTY.contains(&name) || self.open.len() >= DEEPEST {
            return;
        }
        let href = mark("href");
        let to = if name == "a" && !href.is_empty() && !href.contains(':') { (self.leads)(href) } else { self.open.last().and_then(|o| o.to.clone()) };
        let count = mark("start").parse::<u32>().map_or(0, |n| n.saturating_sub(1));
        self.open.push(Open { name: name.into(), look, to, count });
    }

    fn close(&mut self, name: &str) {
        let Some(at) = self.open.iter().rposition(|o| o.name == name) else { return };
        if self.open[at..].iter().any(|o| is_block(&o.name)) {
            self.cut();
        }
        self.open.truncate(at);
    }

    fn text(&mut self, s: &str) {
        if s.is_empty() || self.look().hidden {
            return;
        }
        let s = unescape(s);
        if self.is_in("pre") {
            if !(self.now.kind.is_empty() && s.trim().is_empty()) {
                self.put(&s.replace('\r', ""));
            }
            return;
        }
        // Spaces and new lines are one space; one that does not break is meant.
        let gap = self.now.text.last().is_none_or(|r| r.t.ends_with([' ', '\n']));
        let mut o = String::with_capacity(s.len());
        for c in s.chars() {
            let space = matches!(c, ' ' | '\t' | '\n' | '\r');
            if !space {
                o.push(c);
            } else if !(o.ends_with(' ') || o.is_empty() && gap) {
                o.push(' ');
            }
        }
        if !o.is_empty() && !(self.now.kind.is_empty() && o.trim().is_empty()) {
            self.put(&o);
        }
    }

    /// Text as it is, in the line that is being made.
    fn put(&mut self, s: &str) {
        if self.now.kind.is_empty() {
            let line = self.open.iter().rev().find_map(|o| {
                HEADS.iter().find(|h| **h == o.name).copied().or(match o.name.as_str() {
                    "pre" => Some("pre"),
                    "li" => Some("li"),
                    "blockquote" | "dd" | "table" => Some("p"),
                    _ => None,
                })
            });
            self.now.kind = line.unwrap_or("p");
            self.now.deep = self.open.iter().filter(|o| matches!(o.name.as_str(), "blockquote" | "ul" | "ol" | "dd")).count().min(8) as u8;
            self.now.side = self.look().side.unwrap_or("");
            self.now.mark = std::mem::take(&mut self.mark);
        }
        let (s2, to) = (self.look().on, self.open.last().and_then(|o| o.to.clone()));
        match self.now.text.last_mut().filter(|r| r.s == s2 && r.to == to) {
            Some(r) => r.t.push_str(s),
            None => self.now.text.push(Run { t: s.into(), s: s2, to }),
        }
    }

    /// The line is over.
    fn cut(&mut self) {
        let mut p = std::mem::take(&mut self.now);
        while let Some(r) = p.text.last_mut() {
            r.t.truncate(r.t.trim_end_matches([' ', '\n', '\t']).len());
            if !r.t.is_empty() {
                break;
            }
            p.text.pop();
        }
        // A line with nothing but a space that does not break is there for its room.
        if p.text.iter().any(|r| !r.t.trim().is_empty()) {
            self.push(p);
        }
    }
    fn push(&mut self, mut p: Piece) {
        p.ids = std::mem::take(&mut self.ids);
        self.out.push(p);
    }
}
