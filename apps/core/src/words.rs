//! The words of a name, as search knows them.

use crate::java::{is_letter_or_digit, is_space, plain};
use crate::names::same;

pub(crate) fn is_quote(c: char) -> bool {
    c == '\'' || c == '’'
}

/// Small, without accents; a word goes on over an apostrophe.
pub fn split(s: &str) -> Vec<String> {
    split_plain(&plain(s))
}

fn split_plain(t: &str) -> Vec<String> {
    let mut l = Vec::new();
    let mut w = String::new();
    for c in t.chars() {
        if is_letter_or_digit(c) {
            w.push(c);
        } else if !(is_quote(c) && !w.is_empty()) && !w.is_empty() {
            l.push(std::mem::take(&mut w));
        }
    }
    if !w.is_empty() {
        l.push(w);
    }
    l
}

/// The words of a name, and the other ways to type them: "Loki's" is also "loki", "Spider-Man" also "spiderman".
pub(crate) fn spelt(name: &str) -> Vec<String> {
    let p = plain(name);
    let mut l = split_plain(&p);
    if name.contains(['\'', '’', '-', '.']) {
        for w in p.split(|c: char| is_space(c) || ",:;/()".contains(c)) {
            if let Some(x) = w.strip_suffix("'s").or(w.strip_suffix("’s")) {
                l.extend(split_plain(x));
            }
            let whole = same(w);
            if whole.chars().nth(1).is_some() && !l.contains(&whole) {
                l.push(whole);
            }
        }
    }
    l
}
