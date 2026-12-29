//! Splits a group such as Sports into smaller ones: by the brand in the channel names, then by the service's own categories. The same as Groups.java.

use crate::java::{is_digit, is_letter_or_digit, is_mark, lower, plain, upper};
use crate::names::{LANGUAGES, code};
use crate::{Category, Kind};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub(crate) const OTHER: &str = "Other";
const BRAND: usize = 3;
const LEAST: usize = 12;
const MOST: usize = 40;

type Set = LazyLock<HashSet<&'static str>>;
/// Words that say what a channel is, not whose it is.
static PLAIN: Set = LazyLock::new(|| {
    "sport channel tv live news movie cinema cine film kid music radio event ppv match game football soccer tennis golf racing boxing cricket basketball the al el la le les los das der die canal canale kanal chaine kanali world national international local general entertainment documentary docu family action comedy drama series show classic premium plus extra max new best top free test open info league cup club team hit night day one two three four five six seven eight nine ten قناة قنوات رياضة الرياضة الرياضية رياضية اخبار الاخبار الاخبارية افلام اطفال موسيقى مسلسلات دراما القناة العربية"
        .split(' ')
        .collect()
});
static COUNT: Set = LazyLock::new(|| "one two three four five six seven eight nine ten".split(' ').collect());
static TAGS: Set = LazyLock::new(|| "hd fhd uhd qhd sd hq lq 4k 8k hevc h264 h265 x264 x265 hdr hdr10 1080p 1080i 720p 576p 480p 50fps 60fps raw vip backup multi".split(' ').collect());
/// The same word written another way: what is compared, and what is shown.
static SAME: LazyLock<HashMap<&str, (&str, Option<&str>)>> = LazyLock::new(|| {
    HashMap::from([
        ("sports", ("sport", None)),
        ("movies", ("movie", None)),
        ("channels", ("channel", None)),
        ("kids", ("kid", None)),
        ("events", ("event", None)),
        ("films", ("film", None)),
        ("سبورت", ("sport", Some("Sports"))),
        ("سبورتس", ("sport", Some("Sports"))),
        ("bein", ("bein", Some("beIN"))),
        ("be in", ("bein", Some("beIN"))),
        ("بي ان", ("bein", Some("beIN"))),
        ("بين", ("bein", Some("beIN"))),
        ("canal+", ("canal+", Some("Canal+"))),
        ("canal plus", ("canal+", Some("Canal+"))),
        ("canal +", ("canal+", Some("Canal+"))),
        ("espn", ("espn", Some("ESPN"))),
        ("dazn", ("dazn", Some("DAZN"))),
        ("supersport", ("supersport", Some("SuperSport"))),
        ("eurosport", ("eurosport", Some("Eurosport"))),
        ("يوروسبورت", ("eurosport", Some("Eurosport"))),
        ("sky", ("sky", Some("Sky"))),
        ("fox", ("fox", Some("Fox"))),
        ("mbc", ("mbc", Some("MBC"))),
        ("ام بي سي", ("mbc", Some("MBC"))),
        ("الجزيرة", ("jazeera", Some("Al Jazeera"))),
        ("al jazeera", ("jazeera", Some("Al Jazeera"))),
    ])
});

/// The first words of a name, for comparing and for showing. A number ends them.
#[derive(Default)]
struct Words {
    key: Vec<String>,
    shown: Vec<String>,
    /// How many of them say whose channel it is: 0 when they don't.
    own: usize,
}

fn part(c: char) -> bool {
    is_letter_or_digit(c) || is_mark(c)
}

fn is_plain(k: &str) -> bool {
    let n = k.chars().count();
    n < 2 || PLAIN.contains(k) || n > 3 && code(&upper(k)).is_some() && !SAME.contains_key(k)
}

fn read(name: &str) -> Words {
    let c: Vec<char> = name.chars().collect();
    let mut raw: Vec<String> = Vec::new();
    let mut i = 0;
    while i < c.len() && raw.len() < 7 {
        let mut e = i;
        while e < c.len() && (part(c[e]) || c[e] == '+' || e > i && "&'’".contains(c[e]) && c.get(e + 1).is_some_and(|&x| part(x))) {
            e += 1;
        }
        if e == i {
            i += 1;
            continue;
        }
        raw.push(c[i..e].iter().collect());
        i = e;
    }
    let low: Vec<String> = raw.iter().map(|x| plain(x)).collect();
    let mut w = Words::default();
    let mut i = 0;
    while i < raw.len() && w.key.len() < 4 {
        let (at, mut k, mut s) = (i, low[i].as_str(), raw[i].as_str());
        i += 1;
        if let Some((n, other)) = (2..=3.min(raw.len() - at)).rev().find_map(|n| SAME.get(low[at..at + n].join(" ").as_str()).map(|x| (n, x))) {
            i = at + n;
            w.key.push(other.0.into());
            w.shown.push(other.1.unwrap_or(s).into());
            continue;
        }
        if TAGS.contains(k) || k == "+" {
            continue;
        }
        let bare = k.trim_end_matches(is_digit);
        if bare.is_empty() {
            if w.key.is_empty() { continue } else { break } // "24/7 ..." or "... 3"
        }
        let number = bare.len() < k.len() && bare.chars().count() >= 3; // "ESPN2", but not "TF1"
        if number {
            s = s.trim_end_matches(is_digit);
            k = bare;
        }
        if w.key.is_empty() && k.chars().count() == 2 && at + 1 < raw.len() && s == upper(s) && code(s).is_some() && k != "al" && k != "el" {
            continue; // "AR beIN 1"
        }
        if TAGS.contains(k) {
            continue;
        }
        let other = SAME.get(k);
        if other.is_none() && k.chars().count() > 1 {
            k = k.strip_suffix('+').unwrap_or(k);
        }
        w.key.push(other.map_or(k, |x| x.0).into());
        w.shown.push(other.and_then(|x| x.1).unwrap_or(s).into());
        if number {
            break;
        }
    }
    while w.key.len() > 1 && (w.key[0] == "قناة" || w.key[0] == "قنوات") {
        w.key.remove(0);
        w.shown.remove(0);
    }
    if w.key.first().is_some_and(|k| !is_plain(k)) {
        w.own = 1;
    } else if w.key.len() > 1 && (!is_plain(&w.key[1]) || w.key[0] == "sport" && w.key[1] == "tv") {
        w.own = 2;
    }
    w
}

fn brand(w: &Words) -> Option<String> {
    (w.own > 0).then(|| w.key[..w.own].join(" "))
}

/// The words most of these channels start with, in their usual spelling.
fn label(l: &[&Words]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut within: Vec<&Words> = l.to_vec();
    for i in 0..3 {
        let mut n: HashMap<&str, usize> = HashMap::new();
        let mut best: Option<&str> = None;
        for w in &within {
            if let Some(k) = w.key.get(i) {
                let c = *n.entry(k).and_modify(|x| *x += 1).or_insert(1);
                if best.is_none_or(|b| c > n[b]) {
                    best = Some(k);
                }
            }
        }
        let Some(best) = best else { break };
        if i >= l[0].own && (n[best] * 10 < l.len() * 7 || best.chars().count() < 2 || COUNT.contains(best)) {
            break;
        }
        let mut ways: HashMap<String, usize> = HashMap::new();
        let mut way: Option<String> = None;
        within.retain(|w| w.key.get(i).is_some_and(|k| k == best));
        for w in &within {
            let mut s = w.shown[i].clone();
            let (n, up, low) = (s.chars().count(), upper(&s), lower(&s));
            if n > 1 && s == low && s != up || n > 4 && s == up {
                let f = s.chars().next().map_or(0, char::len_utf8);
                s = upper(&s[..f]) + &lower(&s[f..]);
            }
            let c = *ways.entry(s.clone()).and_modify(|x| *x += 1).or_insert(1);
            // "Sky" rather than "SKY" when both are there.
            let loud = s == upper(&s);
            let better = way.as_ref().is_none_or(|x| {
                let was = *x == upper(x);
                was && !loud || was == loud && c > ways[x]
            });
            if better {
                way = Some(s);
            }
        }
        out.extend(way);
    }
    out.join(" ")
}

/// The smaller groups, largest first and "Other" last, as places in `l`. Empty when they would not help. `l` has a name and the place of its category for each.
pub(crate) fn split(l: &[(&str, Option<usize>)], cats: &[Category]) -> Vec<(String, Vec<usize>)> {
    if l.len() < LEAST {
        return Vec::new();
    }
    let words: Vec<Words> = l.iter().map(|x| read(x.0)).collect();
    let mut brands: HashMap<String, Vec<&Words>> = HashMap::new();
    for w in &words {
        if let Some(b) = brand(w) {
            brands.entry(b).or_default().push(w);
        }
    }
    let names: HashMap<String, String> = brands.into_iter().filter(|x| x.1.len() >= BRAND).map(|(k, v)| (k, label(&v))).collect();
    let named = |w: &Words| brand(w).and_then(|b| names.get(&b).cloned());
    let cat: Vec<Option<String>> = cats
        .iter()
        .map(|c| {
            if c.kind != Kind::Live {
                return None;
            }
            let w = read(&c.name);
            // "Sports" inside Sports says nothing new
            named(&w).or_else(|| w.key.iter().any(|k| !is_plain(k)).then(|| c.name.clone())).or_else(|| (c.language > 0).then(|| LANGUAGES[c.language as usize].into()))
        })
        .collect();
    let mut place: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let name = named(w).or_else(|| l[i].1.and_then(|c| cat.get(c).cloned().flatten())).unwrap_or_else(|| OTHER.into());
        let at = *place.entry(plain(&name)).or_insert_with(|| {
            out.push((name, Vec::new()));
            out.len() - 1
        });
        out[at].1.push(i);
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.1.len()));
    out.retain(|x| x.0 != OTHER && x.1.len() >= BRAND);
    out.truncate(MOST);
    let mut kept = vec![false; l.len()];
    out.iter().flat_map(|x| &x.1).for_each(|&i| kept[i] = true);
    let rest: Vec<usize> = (0..l.len()).filter(|&i| !kept[i]).collect();
    if !rest.is_empty() {
        out.push((OTHER.into(), rest));
    }
    if out.len() < 2 { Vec::new() } else { out }
}
