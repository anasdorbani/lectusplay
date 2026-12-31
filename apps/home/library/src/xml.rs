//! Reads XML as people and other programs really write it: what is broken is left out, and the rest still counts.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    /// With small letters.
    pub name: String,
    pub marks: Vec<(String, String)>,
    pub text: String,
    pub kids: Vec<Node>,
}

const DEEPEST: usize = 24;
const MOST: usize = 50_000;

/// The nodes at the top; there may be several. Text outside of them is not kept.
pub fn read(s: &str) -> Vec<Node> {
    let mut open: Vec<Node> = vec![Node::default()];
    let (mut rest, mut count) = (s, 0);
    while let Some(i) = rest.find('<') {
        put(&mut open, &unescape(&rest[..i]));
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let e = r.find("]]>").unwrap_or(r.len());
            put(&mut open, &r[..e]);
            rest = r.get(e + 3..).unwrap_or("");
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
        } else if let Some(r) = rest.strip_prefix("</") {
            let Some(e) = r.find('>') else { break };
            let name = r[..e].trim().to_lowercase();
            // One that was never opened says nothing; one further out closes all inside it.
            if let Some(at) = open.iter().skip(1).rposition(|n| n.name == name) {
                while open.len() > at + 1 {
                    close(&mut open);
                }
            }
            rest = &r[e + 1..];
        } else {
            let r = &rest[1..];
            let Some(e) = end_of(r).filter(|_| r.starts_with(|c: char| c.is_alphabetic() || c == '_')) else {
                // A bare "<" in a text.
                put(&mut open, "<");
                rest = r;
                continue;
            };
            let (tag, single) = r[..e].strip_suffix('/').map_or((&r[..e], false), |t| (t, true));
            let name = tag.split(char::is_whitespace).next().unwrap_or("").to_lowercase();
            open.push(Node { marks: marks(&tag[tag.find(char::is_whitespace).unwrap_or(tag.len())..]), name, ..Node::default() });
            count += 1;
            if single || open.len() > DEEPEST {
                close(&mut open);
            }
            if count > MOST {
                break;
            }
            rest = &r[e + 1..];
        }
    }
    if !rest.contains('<') {
        put(&mut open, &unescape(rest));
    }
    while open.len() > 1 {
        close(&mut open);
    }
    open.pop().map(|n| n.kids).unwrap_or_default()
}

fn put(open: &mut [Node], text: &str) {
    if let Some(n) = open.last_mut() {
        n.text.push_str(text);
    }
}
fn close(open: &mut Vec<Node>) {
    if let Some(mut n) = open.pop() {
        n.text = n.text.trim().to_string();
        if let Some(up) = open.last_mut() {
            up.kids.push(n);
        }
    }
}
/// The ">" that ends a tag, not one inside quotes.
pub(crate) fn end_of(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (c, quote) {
            ('>', None) => return Some(i),
            ('<', None) => return None,
            ('"' | '\'', None) => quote = Some(c),
            (c, Some(q)) if c == q => quote = None,
            _ => {}
        }
    }
    None
}
pub(crate) fn marks(s: &str) -> Vec<(String, String)> {
    let mut l = vec![];
    let mut rest = s.trim_start();
    while let Some((name, r)) = rest.split_once('=') {
        let r = r.trim_start();
        let Some(q) = r.chars().next().filter(|c| "\"'".contains(*c)) else { break };
        let Some(e) = r[1..].find(q) else { break };
        l.push((name.trim().to_lowercase(), unescape(&r[1..=e])));
        rest = r[e + 2..].trim_start();
    }
    l
}

/// Signs that books and web pages write by a name. Those of 160 to 255 stand in their order.
fn named(n: &str) -> Option<char> {
    const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest \
        Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig \
        agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
    const MORE: [(&str, char); 20] = [
        ("mdash", '—'),
        ("ndash", '–'),
        ("hellip", '…'),
        ("lsquo", '‘'),
        ("rsquo", '’'),
        ("sbquo", '‚'),
        ("ldquo", '“'),
        ("rdquo", '”'),
        ("bdquo", '„'),
        ("lsaquo", '‹'),
        ("rsaquo", '›'),
        ("bull", '•'),
        ("dagger", '†'),
        ("trade", '™'),
        ("euro", '€'),
        ("oelig", 'œ'),
        ("OElig", 'Œ'),
        ("emsp", '\u{2003}'),
        ("ensp", '\u{2002}'),
        ("thinsp", '\u{2009}'),
    ];
    let at = || LATIN.split_ascii_whitespace().position(|x| x == n).and_then(|i| char::from_u32(160 + i as u32));
    MORE.iter().find(|x| x.0 == n).map(|x| x.1).or_else(at)
}

/// "&amp;" and the like as they are meant.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut o = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        o.push_str(&rest[..i]);
        rest = &rest[i..];
        let known = rest.bytes().take(11).position(|b| b == b';').and_then(|e| {
            let c = match &rest[1..e] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                x if named(x).is_some() => named(x)?,
                x => char::from_u32(if let Some(h) = x.strip_prefix("#x").or(x.strip_prefix("#X")) { u32::from_str_radix(h, 16).ok()? } else { x.strip_prefix('#')?.parse().ok()? })?,
            };
            Some((c, e))
        });
        if let Some((c, e)) = known {
            o.push(c);
            rest = &rest[e + 1..];
        } else {
            o.push('&');
            rest = &rest[1..];
        }
    }
    o + rest
}

impl Node {
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.kids.iter().filter(move |k| k.name == name)
    }
    /// The text of the first of these names that has one.
    pub fn text_of<'a>(&'a self, names: &[&str]) -> Option<&'a str> {
        names.iter().find_map(|n| self.kids.iter().find(|k| k.name == *n && !k.text.is_empty())).map(|k| k.text.as_str())
    }
    pub fn mark(&self, name: &str) -> &str {
        self.marks.iter().find(|m| m.0 == name).map_or("", |m| &m.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_it_should_be_and_not() {
        let l = read(r#"<?xml version="1.0"?><!-- x --><movie a='1 > 0'><title>Lamps &amp; Oil &#233;</title><plot><![CDATA[a <b> c]]></plot><empty/></movie>"#);
        assert_eq!((l.len(), l[0].mark("a"), l[0].text_of(&["title"]), l[0].text_of(&["plot"]), l[0].kids.len()), (1, "1 > 0", Some("Lamps & Oil é"), Some("a <b> c"), 3));
        // Never closed, closed twice, a bare sign, an address behind it.
        let l = read("<movie><title>Lamps</title></x><plot>5 < 6 & 7<genre>Drama</movie>https://x.example/1 <episodedetails><title>B");
        assert_eq!((l[0].text_of(&["title"]), l[0].text_of(&["plot"]), l[1].text_of(&["title"])), (Some("Lamps"), Some("5 < 6 & 7"), Some("B")));
        for bad in ["", "<", "</", "<a", "<a b=", "<a b=\"", "&", "&#xffffffff;", "<<<>>>", "<![CDATA[", "<!--", "é<é>é</é>", "<a b='é"] {
            read(bad);
        }
        read(&"<a>".repeat(200_000));
    }
}
