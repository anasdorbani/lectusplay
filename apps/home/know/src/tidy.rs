//! Names made comparable, and texts made short and plain.

use lectusplay_core::group_key;

/// One name in the ways it is compared.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Key {
    raw: String,
    tidy: String,
    /// Without the article in front, and with 2 for II.
    loose: String,
    /// The same of what stands before a colon or a dash, or "".
    head: String,
}

const ARTICLES: [&str; 20] = ["the", "a", "an", "le", "la", "les", "un", "une", "der", "die", "das", "ein", "eine", "el", "los", "las", "il", "lo", "os", "l"];
/// One and ten are missing: "I, Robot" and "Malcolm X" are not numbers.
const ROMAN: [(&str, &str); 13] =
    [("ii", "2"), ("iii", "3"), ("iv", "4"), ("v", "5"), ("vi", "6"), ("vii", "7"), ("viii", "8"), ("ix", "9"), ("xi", "11"), ("xii", "12"), ("xiii", "13"), ("xiv", "14"), ("xv", "15")];

/// The words of a name, small, with "and" for "&".
pub fn words(name: &str) -> Vec<String> {
    let name = name.replace('&', " and ").replace(['\'', '\u{2019}', '.'], "");
    name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(group_key).filter(|w| !w.is_empty()).collect()
}
fn loose(name: &str) -> String {
    // "Lodger, The"
    let turned = name.rsplit_once(", ").filter(|(_, a)| ARTICLES.contains(&a.trim().to_lowercase().as_str())).map(|x| x.0);
    let mut l = words(turned.unwrap_or(name));
    if l.len() > 1 && ARTICLES.contains(&l[0].as_str()) {
        l.remove(0);
    }
    for (i, w) in l.iter_mut().enumerate() {
        if i > 0
            && let Some(r) = ROMAN.iter().find(|r| r.0 == w)
        {
            *w = r.1.into();
        }
    }
    l.concat()
}
/// What stands before a subtitle: "The Lodger" of "The Lodger: A Story of the London Fog".
pub fn head(name: &str) -> Option<&str> {
    let at = [": ", " - ", " – ", " — ", ", or ", " or, "].iter().filter_map(|s| name.find(s)).min()?;
    Some(name[..at].trim()).filter(|h| !h.is_empty())
}

impl Key {
    pub fn of(name: &str) -> Key {
        Key { raw: name.trim().to_lowercase(), tidy: group_key(name), loose: loose(name), head: head(name).map(loose).unwrap_or_default() }
    }

    /// 1 for the same name, less for one that is written another way, and under 0.66 for another name.
    pub fn like(&self, o: &Key) -> f32 {
        let is = |a: &str, b: &str| !a.is_empty() && a == b;
        if is(&self.raw, &o.raw) {
            1.0
        } else if is(&self.tidy, &o.tidy) {
            0.98
        } else if is(&self.loose, &o.loose) {
            0.95
        } else if is(&self.head, &o.loose) || is(&self.loose, &o.head) {
            0.8
        } else {
            0.65 * pairs(&self.loose, &o.loose)
        }
    }
}

/// How many pairs of letters two names share, 0 to 1.
fn pairs(a: &str, b: &str) -> f32 {
    let two = |s: &str| {
        let c: Vec<char> = s.chars().take(200).collect();
        c.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
    };
    let (a, mut b) = (two(a), two(b));
    let all = a.len() + b.len();
    let shared = a.iter().filter(|x| b.iter().position(|y| y == *x).map(|i| b.swap_remove(i)).is_some()).count();
    if all == 0 { 0.0 } else { 2.0 * shared as f32 / all as f32 }
}

/// Text without the marks of a web page.
pub fn unmarked(html: &str) -> String {
    let mut o = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        o += &rest[..i];
        let Some(end) = rest[i..].find('>') else {
            rest = &rest[i..];
            break;
        };
        let tag = &rest[i..i + end];
        if tag.starts_with("<br") || tag.starts_with("</p") || tag.starts_with("</li") {
            o.push(' ');
        }
        rest = &rest[i + end + 1..];
    }
    o += rest;
    for (a, b) in [("&quot;", "\""), ("&#39;", "'"), ("&#039;", "'"), ("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")] {
        o = o.replace(a, b);
    }
    // "sea.Then": two lines that lost what was between them.
    let mut t = String::with_capacity(o.len());
    let c: Vec<char> = o.chars().collect();
    for (i, x) in c.iter().enumerate() {
        t.push(*x);
        if matches!(x, '.' | '!' | '?') && i > 0 && c[i - 1].is_lowercase() && c.get(i + 1).is_some_and(|n| n.is_uppercase()) {
            t.push(' ');
        }
    }
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whole sentences from the beginning, up to about `most` letters; at least one, cut when it is much longer.
pub fn sentences(text: &str, most: usize) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let c: Vec<char> = t.chars().collect();
    if c.len() <= most {
        return t;
    }
    let mut end = 0;
    for i in 0..c.len() {
        if i >= most && end > 0 || i > most * 2 {
            break;
        }
        let wide = matches!(c[i], '。' | '！' | '？');
        if !wide && !matches!(c[i], '.' | '!' | '?' | '؟' | '।') {
            continue;
        }
        let mut e = i + 1;
        while e < c.len() && matches!(c[e], '"' | '»' | '”' | '’' | ')' | '」') {
            e += 1;
        }
        // Not after "J." or "Dr."
        let word = c[..i].iter().rev().take_while(|x| x.is_alphanumeric()).count();
        let short = c[i] == '.' && word < 3 && c[..i].last().is_some_and(|x| x.is_alphabetic());
        if (wide || e == c.len() || c[e] == ' ') && !short && e <= most.max(end + most) {
            end = e;
        }
    }
    if end > 0 { c[..end].iter().collect() } else { c[..most].iter().collect::<String>().trim_end().to_string() + "…" }
}

/// The first letter large, as genres stand in a list.
pub fn large(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// "%C3%A9" for "é", for a part of an address.
pub fn enc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            o.push(b as char);
        } else {
            o += &format!("%{b:02X}");
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn like(a: &str, b: &str) -> f32 {
        Key::of(a).like(&Key::of(b))
    }

    #[test]
    fn names() {
        assert_eq!(like("Metropolis", "metropolis "), 1.0);
        assert_eq!(like("Dracula", "Drácula"), 0.98);
        assert_eq!(like("Tide & Lamp", "Tide and Lamp"), 0.98);
        assert_eq!(like("The Lodger", "Lodger, The"), 0.95);
        assert_eq!(like("The Lodger", "Lodger"), 0.95);
        assert_eq!(like("Harbour Lights 2", "Harbour Lights II"), 0.95);
        assert_eq!(like("The Lodger", "The Lodger: A Story of the London Fog"), 0.8);
        assert!(like("The Lodger", "The Lodgers") < 0.65);
        assert!(like("Harbour Lights II", "Harbour Lights III") < 0.65);
        assert!(like("Nosferatu", "Metropolis") < 0.2);
        // Nothing to compare is not the same.
        assert!(like("", "") == 0.0 && like("???", "!!!") == 0.0);
        assert_eq!(like("???", "???"), 1.0);
        assert_eq!(like("Мать", "мать"), 1.0);
    }

    #[test]
    fn texts() {
        assert_eq!(unmarked("At sea.Then home. U.S.A."), "At sea. Then home. U.S.A.");
        assert_eq!(unmarked("<p>Rain &amp; <b>fog</b>.</p><p>Then sun.</p> 3 < 4"), "Rain & fog. Then sun. 3 < 4");
        let t = "A film by F. W. Murnau about a count. He travels by ship. Then a great many other things happen in the town.";
        assert_eq!(sentences(t, 60), "A film by F. W. Murnau about a count. He travels by ship.");
        assert_eq!(sentences(t, 5), "A fil…");
        assert_eq!(sentences("Short.", 60), "Short.");
        assert_eq!(sentences("夜の港。船が来る。そして朝になる。", 9), "夜の港。船が来る。");
    }
}
