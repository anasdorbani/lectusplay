//! What Java's strings and patterns do, where Rust's do something else. The names must come out the same in every LectusPlay app.

use std::borrow::Cow;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// Java's `\s`.
pub(crate) fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r')
}

/// Java's `String.trim`.
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(|c| c <= ' ')
}

/// Java looks at halves of the rarer letters (above U+FFFF), and those are no letters to it.
pub(crate) fn is_letter_or_digit(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    use GeneralCategory::*;
    c <= '\u{ffff}' && matches!(c.general_category(), UppercaseLetter | LowercaseLetter | TitlecaseLetter | ModifierLetter | OtherLetter | DecimalNumber)
}

pub(crate) fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || !c.is_ascii() && c <= '\u{ffff}' && c.general_category() == GeneralCategory::DecimalNumber
}

/// A letter in a pattern, `\p{L}`.
pub(crate) fn is_letter(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    use GeneralCategory::*;
    matches!(c.general_category(), UppercaseLetter | LowercaseLetter | TitlecaseLetter | ModifierLetter | OtherLetter)
}

pub(crate) fn is_mark(c: char) -> bool {
    !c.is_ascii() && c <= '\u{ffff}' && c.general_category() == GeneralCategory::NonspacingMark
}

/// `String.hashCode`.
pub(crate) fn hash_code(s: &str) -> u32 {
    s.encode_utf16().fold(0, |h: u32, c| h.wrapping_mul(31).wrapping_add(c as u32))
}

/// `String.length`.
pub(crate) fn len16(s: &str) -> usize {
    if s.is_ascii() { s.len() } else { s.encode_utf16().count() }
}

pub(crate) fn upper(s: &str) -> String {
    if s.is_ascii() { s.to_ascii_uppercase() } else { s.to_uppercase() }
}

pub(crate) fn lower(s: &str) -> String {
    if s.is_ascii() { s.to_ascii_lowercase() } else { s.to_lowercase() }
}

/// `Character.toLowerCase(Character.toUpperCase(c))`: one letter always stays one letter, and rarer ones (above U+FFFF) stay as they are.
pub(crate) fn small(c: char) -> char {
    fn only(mut l: impl Iterator<Item = char>) -> Option<char> {
        l.next().filter(|_| l.next().is_none())
    }
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    if c > '\u{ffff}' {
        return c;
    }
    let up = only(c.to_uppercase()).unwrap_or(c);
    if up == '\u{130}' { 'i' } else { only(up.to_lowercase()).unwrap_or(up) }
}

/// Small letters without accents.
pub fn plain(s: &str) -> String {
    let t = lower(s);
    if t.is_ascii() { t } else { t.nfd().filter(|&c| !is_mark(c)).collect() }
}

/// First `n` of Java's characters; never half a letter.
pub(crate) fn clip(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    let mut had = 0;
    for (i, c) in s.char_indices() {
        had += c.len_utf16();
        if had > n {
            return &s[..i];
        }
    }
    s
}

/// `Double.parseDouble`, but 0 for anything that is not a number.
pub(crate) fn double(s: &str) -> f64 {
    let mut t = trim(s);
    if let Some(x) = t.strip_suffix(['d', 'D', 'f', 'F']) {
        t = x;
    }
    if !t.ends_with(|c: char| c.is_ascii_digit() || c == '.') || t.bytes().any(|b| b.is_ascii_alphabetic() && b != b'e' && b != b'E') {
        return 0.0;
    }
    t.parse().unwrap_or(0.0)
}

/// Java's way of making a whole number of it.
pub(crate) fn number(s: Option<&str>) -> i64 {
    match s {
        Some(s) if !s.is_empty() => double(s) as i64,
        _ => 0,
    }
}

pub(crate) fn decimal(s: Option<&str>) -> f32 {
    let Some(s) = s else { return 0.0 };
    let t = if s.contains(',') { Cow::Owned(s.replace(',', ".")) } else { Cow::Borrowed(s) };
    let t = trim(&t);
    let t = t.strip_suffix(['d', 'D', 'f', 'F']).unwrap_or(t);
    if !t.ends_with(|c: char| c.is_ascii_digit() || c == '.') || t.bytes().any(|b| b.is_ascii_alphabetic() && b != b'e' && b != b'E') {
        return 0.0;
    }
    t.parse().unwrap_or(0.0)
}

/// A pattern as Java reads it. `ci` is Java's `(?i)`, which only knows A to Z.
pub(crate) struct Rx {
    /// The same without looking around, which is much faster and never misses anything: most names stop here.
    quick: Option<regex::Regex>,
    full: Option<fancy_regex::Regex>,
}

/// Where the groups of a match are.
pub(crate) struct Caps<'a> {
    text: &'a str,
    at: Vec<Option<(usize, usize)>>,
}

impl<'a> Caps<'a> {
    pub fn get(&self, i: usize) -> Option<&'a str> {
        self.at.get(i).copied().flatten().map(|(a, b)| &self.text[a..b])
    }
    pub fn str(&self, i: usize) -> &'a str {
        self.get(i).unwrap_or("")
    }
    pub fn start(&self) -> usize {
        self.at[0].map_or(0, |x| x.0)
    }
    pub fn end(&self) -> usize {
        self.at[0].map_or(0, |x| x.1)
    }
    pub fn start_of(&self, i: usize) -> Option<usize> {
        self.at.get(i).copied().flatten().map(|x| x.0)
    }
}

impl Rx {
    pub fn new(p: &str, ci: bool) -> Rx {
        let (full, looks) = translate(p, ci, false);
        let (quick, _) = translate(p, ci, true);
        let quick = regex::Regex::new(&quick).unwrap_or_else(|e| panic!("{p}: {e}"));
        let full = looks.then(|| fancy_regex::Regex::new(&full).unwrap_or_else(|e| panic!("{p}: {e}")));
        Rx { quick: Some(quick), full }
    }

    /// Java's `matches()`: the whole text.
    pub fn whole(p: &str, ci: bool) -> Rx {
        Rx::new(&format!("^(?:{p})\\z"), ci)
    }

    pub fn is_match(&self, s: &str) -> bool {
        self.quick.as_ref().is_none_or(|q| q.is_match(s)) && self.full.as_ref().is_none_or(|f| f.is_match(s).unwrap_or(false))
    }

    pub fn find<'a>(&self, s: &'a str) -> Option<Caps<'a>> {
        self.find_at(s, 0)
    }

    pub fn find_at<'a>(&self, s: &'a str, from: usize) -> Option<Caps<'a>> {
        if let Some(f) = &self.full {
            if from == 0 && self.quick.as_ref().is_some_and(|q| !q.is_match(s)) {
                return None;
            }
            let c = f.captures_from_pos(s, from).ok().flatten()?;
            return Some(Caps { text: s, at: c.iter().map(|m| m.map(|m| (m.start(), m.end()))).collect() });
        }
        let q = self.quick.as_ref()?;
        if from == 0 && !q.is_match(s) {
            return None;
        }
        let c = q.captures_at(s, from)?;
        Some(Caps { text: s, at: c.iter().map(|m| m.map(|m| (m.start(), m.end()))).collect() })
    }

    /// `replaceAll` with something worked out for each match.
    pub fn replace<'a>(&self, s: &'a str, mut to: impl FnMut(&Caps) -> String) -> Cow<'a, str> {
        let mut out = String::new();
        let (mut done, mut from, mut any) = (0, 0, false);
        while from <= s.len() {
            let Some(m) = self.find_at(s, from) else { break };
            any = true;
            out.push_str(&s[done..m.start()]);
            out.push_str(&to(&m));
            done = m.end();
            from = if m.end() > m.start() { m.end() } else { m.end() + s[m.end()..].chars().next().map_or(1, char::len_utf8) };
        }
        if !any {
            return Cow::Borrowed(s);
        }
        out.push_str(&s[done..]);
        Cow::Owned(out)
    }
}

/// Java's pattern in Rust's words. Second: whether it looks around. Bare: without that.
fn translate(p: &str, ci: bool, bare: bool) -> (String, bool) {
    const S: &str = r" \t\n\x0b\x0c\r";
    let c: Vec<char> = p.chars().collect();
    let mut o = String::new();
    let (mut i, mut class, mut looks) = (0, false, false);
    while i < c.len() {
        match c[i] {
            '\\' => {
                i += 1;
                match c[i] {
                    's' if class => o.push_str(S),
                    's' => o.push_str(&format!("[{S}]")),
                    'S' => o.push_str(&format!("[^{S}]")),
                    'd' if class => o.push_str("0-9"),
                    'd' => o.push_str("[0-9]"),
                    'w' if class => o.push_str("A-Za-z0-9_"),
                    'w' => o.push_str("[A-Za-z0-9_]"),
                    'W' => o.push_str("[^A-Za-z0-9_]"),
                    'p' | 'P' => {
                        while c[i] != '}' {
                            if c[i] == 'p' || c[i] == 'P' {
                                o.push('\\');
                            }
                            o.push(c[i]);
                            i += 1;
                        }
                        o.push('}');
                    }
                    x => {
                        o.push('\\');
                        o.push(x);
                    }
                }
            }
            '[' if !class => {
                class = true;
                o.push('[');
                if c[i + 1] == '^' {
                    o.push('^');
                    i += 1;
                }
            }
            ']' if class => {
                class = false;
                o.push(']');
            }
            x if class && "[&~".contains(x) => {
                o.push('\\');
                o.push(x);
            }
            '.' if !class => o.push_str(r"[^\n\r\x{85}\x{2028}\x{2029}]"),
            // Also in front of a last line end.
            '$' if !class => o.push_str(r"(?:\r\n|[\n\r\x{85}\x{2028}\x{2029}])?\z"),
            '(' if !class && c.get(i + 1) == Some(&'?') => {
                let look = c[i + 2] == '=' || c[i + 2] == '!' || c[i + 2] == '<';
                looks |= look;
                if look && bare {
                    // To its closing bracket.
                    let (mut depth, mut inside) = (0, false);
                    loop {
                        match c[i] {
                            '\\' => i += 1,
                            '[' if !inside => inside = true,
                            ']' if inside => inside = false,
                            '(' if !inside => depth += 1,
                            ')' if !inside => depth -= 1,
                            _ => {}
                        }
                        if depth == 0 {
                            break;
                        }
                        i += 1;
                    }
                } else {
                    let n = if c[i + 2] == '<' { 4 } else { 3 };
                    o.extend(&c[i..i + n]);
                    i += n - 1;
                }
            }
            x if ci && x.is_ascii_alphabetic() => {
                let both = [x.to_ascii_lowercase(), x.to_ascii_uppercase()];
                if class {
                    o.extend(both);
                } else {
                    o.push('[');
                    o.extend(both);
                    o.push(']');
                }
            }
            x => o.push(x),
        }
        i += 1;
    }
    (o, looks)
}

macro_rules! rx {
    ($($name:ident = $make:ident($p:expr, $ci:expr);)*) => {
        $(static $name: std::sync::LazyLock<crate::java::Rx> = std::sync::LazyLock::new(|| crate::java::Rx::$make($p, $ci));)*
    };
}
pub(crate) use rx;
