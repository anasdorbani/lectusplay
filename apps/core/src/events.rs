//! Finds matches in the guide: "Cup: Harbour City v Northgate" on three channels is one match with three channels.

use crate::Programme;
use crate::java::lower;

/// What a match is called in the lists, with the words that tell it. The first that fits counts, so the narrow ones come first.
const SPORTS: [(&str, &[&str]); 13] = [
    ("American football", &["nfl", "american football", "college football", "ncaa football", "super bowl", "cfl"]),
    ("Basketball", &["nba", "wnba", "basketball", "basket", "euroleague", "ncaab", "eurocup"]),
    ("Ice hockey", &["nhl", "ice hockey", "hockey", "khl", "stanley cup", "eishockey"]),
    ("Baseball", &["mlb", "baseball", "world series"]),
    ("Tennis", &["tennis", "atp", "wta", "wimbledon", "roland garros", "davis cup"]),
    ("Cricket", &["cricket", "ipl", "t20", "odi", "ashes", "the hundred", "test match"]),
    ("Rugby", &["rugby", "six nations", "super league", "top 14", "nrl", "premiership rugby"]),
    ("Racing", &["formula 1", "formula one", "f1", "grand prix", "motogp", "moto2", "moto3", "nascar", "indycar", "rally", "wrc", "superbike", "formula e", "le mans"]),
    ("Fighting", &["ufc", "boxing", "boxe", "mma", "bellator", "pfl", "kickboxing", "wrestling", "wwe", "aew"]),
    ("Golf", &["golf", "pga", "ryder cup", "the masters"]),
    ("Cycling", &["cycling", "tour de france", "giro", "vuelta", "cyclisme", "ciclismo"]),
    ("Handball and volleyball", &["handball", "volleyball", "volley"]),
    (
        "Football",
        &[
            "football",
            "soccer",
            "fussball",
            "fußball",
            "fútbol",
            "futbol",
            "calcio",
            "voetbal",
            "futebol",
            "premier league",
            "champions league",
            "europa league",
            "conference league",
            "nations league",
            "championship",
            "la liga",
            "laliga",
            "serie a",
            "serie b",
            "bundesliga",
            "ligue 1",
            "ligue 2",
            "eredivisie",
            "super lig",
            "süper lig",
            "fa cup",
            "efl",
            "carabao cup",
            "dfb",
            "coupe de france",
            "copa",
            "mls",
            "fifa",
            "uefa",
            "afcon",
            "euro qualifier",
            "world cup",
            "saudi pro league",
        ],
    ),
];

/// Not the match itself.
const NOT: [&str; 22] = [
    "highlights",
    "classic",
    "classics",
    "replay",
    "rewind",
    "review",
    "preview",
    "best of",
    "greatest",
    "magazine",
    "repeat",
    "build up",
    "build-up",
    "countdown",
    "post match",
    "post-match",
    "pre match",
    "pre-match",
    "documentary",
    "résumé",
    "the story",
    "press conference",
];

/// What one title says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Match {
    pub home: String,
    /// "" for a race, and whatever else has no two sides.
    pub away: String,
    /// "Cup, quarter-final", or "".
    pub league: String,
    /// One of the names above, or "".
    pub sport: &'static str,
}

/// A match, with every place that shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Event<K> {
    pub what: Match,
    /// Of the first that begins; 0 when only the name of a channel tells of it.
    pub start: i64,
    pub stop: i64,
    /// Channel, start and end there, in the order they were given.
    pub on: Vec<(K, i64, i64)>,
}

/// Whether the words stand in there as words of their own.
fn has(text: &str, words: &str) -> bool {
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    text.match_indices(words).any(|(i, _)| edge(text[..i].chars().next_back()) && edge(text[i + words.len()..].chars().next()))
}

fn sport(text: &str) -> &'static str {
    SPORTS.iter().find(|s| s.1.iter().any(|w| has(text, w))).map_or("", |s| s.0)
}

/// Without the small raised letters that guides put behind a title, and without what stands in brackets.
fn clean(title: &str) -> String {
    let mut deep = 0;
    let mut s = String::with_capacity(title.len());
    for c in title.chars() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep = (deep - 1i32).max(0),
            _ if deep > 0 => {}
            '\u{2b0}'..='\u{2ff}' | '\u{1d2c}'..='\u{1d6a}' | '\u{1d9b}'..='\u{1dbf}' | '\u{2070}'..='\u{209f}' => {}
            '–' | '—' | '|' => s.push('-'),
            c if c.is_whitespace() => s.push(' '),
            c => s.push(c),
        }
    }
    s.split(' ').filter(|w| !w.is_empty() && !["live", "live:", "live!", "new:", "en direct", "uhd", "4k", "hd", "fhd"].contains(&lower(w).as_str())).collect::<Vec<_>>().join(" ")
}

/// "20:00", "8pm": everything from there on is no name.
fn is_time(w: &str) -> bool {
    let w = lower(w);
    let n = w.trim_end_matches(['a', 'p', 'm', 'h', 'u', 'k', 'e', 't']);
    n.starts_with(|c: char| c.is_ascii_digit()) && (n.contains(':') || n.len() < w.len()) && n.chars().all(|c| c.is_ascii_digit() || c == ':')
}

/// A quick look that leaves out nearly all titles: a guide has hundreds of thousands.
fn may_be(title: &str, sure: bool) -> bool {
    let b = title.as_bytes();
    b.windows(3).any(|w| w[0] == b' ' && (w[1] | 32 == b'v' && matches!(w[2] | 32, b's' | b'.' | b' ') || w[1] == b'@'))
        || sure && (b.windows(3).any(|w| w == b" - ") || !title.is_ascii() || !["rand prix", "RAND PRIX", "ormula", "ORMULA", "oto", "ASCAR", "ndy", "ally", "F1"].iter().all(|w| !title.contains(w)))
}

fn side(s: &str) -> Option<String> {
    let s = s.trim_matches(|c: char| c == ' ' || c == '-' || c == ',' || c == ':' || c == '.').to_string();
    let n = s.chars().count();
    (n > 1 && n < 42 && s.split(' ').count() < 7 && s.chars().filter(|c| c.is_alphabetic()).count() > 1).then_some(s)
}

/// Reads a title. `more` is what the guide says below it, `sure` that the channel is one for sports: elsewhere "Kramer vs. Kramer" is a film.
pub fn read_match(title: &str, more: &str, sure: bool) -> Option<Match> {
    if !may_be(title, sure) {
        return None;
    }
    let s = clean(title);
    let low = lower(&s);
    if NOT.iter().any(|w| has(&low, w)) {
        return None;
    }
    let mut kind = sport(&low);
    if kind.is_empty() {
        kind = sport(&lower(&more.chars().take(160).collect::<String>()));
    }
    // Small letters can have another length, so the place is only used where it fits.
    let at = |w: &str| low.find(w).filter(|i| low.len() == s.len() && s.is_char_boundary(*i) && s.is_char_boundary(i + w.len())).map(|i| (i, i + w.len()));
    let clear = [" vs. ", " vs ", " v. ", " v ", " @ "].iter().find_map(|w| at(w));
    let (from, to) = match clear {
        Some(x) if sure || !sport(&low).is_empty() => x,
        // "Fussball: Hafenstadt - Nordtor": a line between two names says it only together with a sport.
        None if sure && !sport(&low).is_empty() && s.contains(": ") && low.matches(" - ").count() == 1 => at(" - ")?,
        None if sure && kind == "Racing" && ["grand prix", "race", "qualifying", "sprint", "practice"].iter().any(|w| has(&low, w)) => {
            return Some(Match { home: side(&s).or_else(|| side(s.rsplit(": ").next()?))?, sport: kind, ..Default::default() });
        }
        _ => return None,
    };
    let (left, right) = (&s[..from], &s[to..]);
    let cut = [": ", " - "].iter().filter_map(|w| left.rfind(w).map(|i| (i, i + w.len()))).max();
    let (before, home) = cut.map_or(("", left), |(a, b)| (&left[..a], &left[b..]));
    let end = [": ", " - ", ", ", " @ ", ". "].iter().filter_map(|w| right.find(w).map(|i| (i, i + w.len()))).min();
    let (away, after) = end.map_or((right, ""), |(a, b)| (&right[..a], &right[b..]));
    let away = away.split(' ').take_while(|w| !is_time(w)).collect::<Vec<_>>().join(" ");
    let league = [before, after].into_iter().map(|x| x.trim_matches([' ', '-', ':', ','])).find(|x| !x.is_empty() && !x.split(' ').any(is_time)).unwrap_or("");
    let (home, away) = (side(home)?, side(&away)?);
    (lower(&home) != lower(&away)).then(|| Match { home, away, league: league.chars().take(60).collect(), sport: kind })
}

/// A name without what one guide writes and another leaves out.
pub fn team_key(name: &str) -> String {
    let l = lower(name);
    let w: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let some: Vec<&str> = w.iter().copied().filter(|w| !["fc", "afc", "cf", "sc", "ac", "bc", "the", "utd", "united", "club", "de"].contains(w)).collect();
    if some.is_empty() { w.concat() } else { some.concat() }
}

/// Another channel may begin with the talk before it, or show it an hour later.
const NEAR: i64 = 75 * 60_000;

/// Each match once, the soonest first. `guide` gives a channel, whether it is one for sports, and a programme, in any order.
pub fn find_events<'a, K: Copy>(guide: impl IntoIterator<Item = (K, bool, &'a Programme)>) -> Vec<Event<K>> {
    let mut l: Vec<(String, K, i64, i64, Match)> = vec![];
    for (k, sure, p) in guide {
        if let Some(m) = read_match(&p.title, p.text.as_deref().unwrap_or(""), sure) {
            let mut two = [team_key(&m.home), team_key(&m.away)];
            two.sort();
            l.push((two.join("|"), k, p.start, p.stop, m));
        }
    }
    l.sort_by(|a, b| (&a.0, a.2).cmp(&(&b.0, b.2)));
    let mut out: Vec<(String, Event<K>)> = vec![];
    for (key, k, start, stop, m) in l {
        match out.last_mut() {
            Some((had, e)) if *had == key && start - e.start <= NEAR => {
                e.on.push((k, start, stop));
                e.stop = e.stop.max(stop);
                if e.what.league.is_empty() {
                    e.what.league = m.league;
                }
                if e.what.sport.is_empty() {
                    e.what.sport = m.sport;
                }
            }
            _ => out.push((key, Event { what: m, start, stop, on: vec![(k, start, stop)] })),
        }
    }
    let mut out: Vec<_> = out.into_iter().map(|x| x.1).collect();
    out.sort_by_key(|e| e.start);
    out
}

/// A channel that is there for one match and is called like it: "EVENT 4: Harbour City vs Northgate 8pm".
pub fn event_channel(name: &str) -> Option<Match> {
    let m = read_match(name, "", true)?;
    (!m.away.is_empty()).then_some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(title: &str) -> Option<(String, String, String, &'static str)> {
        read_match(title, "", true).map(|m| (m.home, m.away, m.league, m.sport))
    }
    fn is(title: &str, home: &str, away: &str, league: &str, sport: &str) {
        assert_eq!(m(title), Some((home.into(), away.into(), league.into(), SPORTS.iter().map(|s| s.0).find(|s| *s == sport).unwrap_or(""))), "{title}");
    }

    #[test]
    fn titles() {
        is("Harbour City v Northgate", "Harbour City", "Northgate", "", "");
        is("Live: Premier League: Harbour City vs. Northgate ᴸᶦᵛᵉ", "Harbour City", "Northgate", "Premier League", "Football");
        is("Premier League - Harbour City v Northgate (Live)", "Harbour City", "Northgate", "Premier League", "Football");
        is("NBA Basketball: Lakeside @ Eastferry", "Lakeside", "Eastferry", "NBA Basketball", "Basketball");
        is("Lakeside vs Eastferry, NHL", "Lakeside", "Eastferry", "NHL", "Ice hockey");
        is("Fussball: Hafenstadt - Nordtor", "Hafenstadt", "Nordtor", "Fussball", "Football");
        is("Étoile du Port v Saint-Aubin – Ligue 1", "Étoile du Port", "Saint-Aubin", "Ligue 1", "Football");
        is("Formula 1: Harbour Grand Prix", "Formula 1: Harbour Grand Prix", "", "", "Racing");
        is("EVENT 04: Redmoor vs Vale 20:00", "Redmoor", "Vale", "EVENT 04", "");
    }

    #[test]
    fn what_is_none() {
        for t in ["Harbour City v Northgate Highlights", "Classic Match: Redmoor v Vale", "Sports Tonight", "Racing Today - The Studio", "v", "A v B", "Redmoor v Redmoor", "Football - The Weekend"] {
            assert_eq!(m(t), None, "{t}");
        }
        assert_eq!(read_match("Kramer vs. Kramer", "A film", false), None);
        assert!(read_match("Boxing: Hale vs Brook", "", false).is_some());
    }

    #[test]
    fn one_match_on_many_channels() {
        let p = |t: &str, start: i64| Programme { channel: String::new(), start: start * 60_000, stop: (start + 120) * 60_000, title: t.into(), text: None };
        let l = [p("Harbour City v Northgate", 30), p("Cup: Northgate v Harbour City FC", 0), p("Harbour City v Northgate", 3000), p("Redmoor v Vale", 10), p("Evening News", 0)];
        let e = find_events(l.iter().enumerate().map(|(i, p)| (i, true, p)));
        let short: Vec<_> = e.iter().map(|e| (e.what.home.as_str(), e.what.league.as_str(), e.start / 60_000, e.stop / 60_000, e.on.iter().map(|o| o.0).collect::<Vec<_>>())).collect();
        assert_eq!(short, [("Northgate", "Cup", 0, 150, vec![1, 0]), ("Redmoor", "", 10, 130, vec![3]), ("Harbour City", "", 3000, 3120, vec![2])]);
    }
}
