//! The little XML that screens speak. Names count without what stands before their colon.

/// The insides of all elements of this name that do not lie in one of the same name.
pub fn all<'a>(x: &'a str, name: &str) -> Vec<&'a str> {
    let (mut l, mut at, mut open) = (vec![], 0, None::<(usize, usize)>);
    while let Some(b) = x[at..].find('<').map(|i| at + i) {
        if let Some(r) = x[b..].strip_prefix("<![CDATA[") {
            at = r.find("]]>").map_or(x.len(), |i| b + 9 + i + 3);
            continue;
        }
        if let Some(r) = x[b..].strip_prefix("<!--") {
            at = r.find("-->").map_or(x.len(), |i| b + 4 + i + 3);
            continue;
        }
        let Some(e) = x[b..].find('>').map(|i| b + i) else { break };
        let tag = &x[b + 1..e];
        let end = tag.starts_with('/');
        let word = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        if word.rsplit(':').next() == Some(name) {
            match (&mut open, end, tag.ends_with('/')) {
                (None, false, true) => l.push(""),
                (None, false, false) => open = Some((e + 1, 1)),
                (Some(o), false, false) => o.1 += 1,
                (Some((from, 1)), true, _) => {
                    l.push(&x[*from..b]);
                    open = None;
                }
                (Some(o), true, _) => o.1 -= 1,
                _ => {}
            }
        }
        at = e + 1;
    }
    l
}
/// The text of the first one, or "".
pub fn text(x: &str, name: &str) -> String {
    all(x, name).first().map_or(String::new(), |t| plain(t.trim()))
}

pub fn plain(s: &str) -> String {
    if let Some(r) = s.strip_prefix("<![CDATA[").and_then(|r| r.strip_suffix("]]>")) {
        return r.into();
    }
    let (mut o, mut r) = (String::with_capacity(s.len()), s);
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let Some(e) = r.bytes().take(12).position(|b| b == b';') else {
            o.push('&');
            r = &r[1..];
            continue;
        };
        let c = match &r[1..e] {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        match c {
            Some(c) => o.push(c),
            None => o.push_str(&r[..=e]),
        }
        r = &r[e + 1..];
    }
    o + r
}

pub fn safe(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            '\t' | '\n' | '\r' => o.push(' '),
            // Not allowed in XML at all.
            c if c < ' ' || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads() {
        let x = "<?xml version='1.0'?><s:Envelope xmlns:s=\"a>b\"><!-- <v>0</v> --><s:Body><u:v a='1'> x &amp; &#233;&#x41;&nope; & </u:v><v/><d><d>in</d>out</d><v><![CDATA[<b>]]></v>";
        assert_eq!(all(x, "v"), [" x &amp; &#233;&#x41;&nope; & ", "", "<![CDATA[<b>]]>"]);
        assert_eq!((text(x, "v").as_str(), text(x, "d").as_str(), text(x, "none").as_str()), ("x & éA&nope; &", "<d>in</d>out", ""));
        assert_eq!(plain(&safe("<a b=\"c\">'&é\u{1}")), "<a b=\"c\">'&é");
        for n in 0..x.len() {
            if x.is_char_boundary(n) {
                all(&x[..n], "v");
                all(&x[n..], "d");
                plain(&x[n..]);
            }
        }
    }
}
