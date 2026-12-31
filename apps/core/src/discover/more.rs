//! What else is known of a film or show, from Wikidata: awards, money, places. And when the next episode comes, from TVmaze.
use super::mark::thank;
use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Award {
    pub name: String,
    /// Or 0.
    pub year: i32,
    /// Otherwise it was only named for it.
    pub won: bool,
    /// For a title who got it, for a person what for; or "".
    pub of: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Money {
    pub amount: i64,
    /// "USD", or its name when it has no such code.
    pub currency: String,
    /// "worldwide", "United States", or "" when it is not said.
    pub place: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NextEpisode {
    pub season: i32,
    /// 0 for a special.
    pub number: i32,
    pub name: String,
    pub date: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoreTold {
    /// Won ones first, then the newest.
    pub awards: Vec<Award>,
    pub budget: Vec<Money>,
    pub income: Vec<Money>,
    pub languages: Vec<String>,
    pub countries: Vec<String>,
    /// Where it was filmed.
    pub places: Vec<String>,
    /// What it is based on.
    pub after: Vec<String>,
    pub music: Vec<String>,
    pub companies: Vec<String>,
    /// Of a show, as TVmaze calls it: "Running", "Ended", "To Be Determined", "In Development".
    pub state: String,
    /// The channel or service a show was made for.
    pub on: String,
    pub next: Option<NextEpisode>,
    pub from: Vec<String>,
}

/// Names in English, or those that are the same everywhere.
pub(super) const LABELS: &str = "SERVICE wikibase:label{bd:serviceParam wikibase:language \"en,mul\"}";

/// A name, or "" when Wikidata has only a number for it.
pub(super) fn label(o: &Json, k: &str) -> String {
    let s = value(o, k);
    let bare = s.strip_prefix('Q').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if bare || s.starts_with("http") { String::new() } else { s }
}
pub(super) fn is_item(q: &str) -> bool {
    q.strip_prefix('Q').is_some_and(|n| !n.is_empty() && n.len() < 13 && n.bytes().all(|b| b.is_ascii_digit()))
}
/// Rows with k ("won" or "named"), vLabel, t and wLabel. One that was won is not said again as named.
pub(super) fn awards(l: &[Json]) -> Vec<Award> {
    let mut o: Vec<Award> = vec![];
    for x in l {
        let a = Award { name: label(x, "vLabel"), year: year(&value(x, "t")), won: value(x, "k") == "won", of: label(x, "wLabel") };
        if !a.name.is_empty() && !o.contains(&a) {
            o.push(a);
        }
    }
    let won: Vec<Award> = o.iter().filter(|a| a.won).cloned().collect();
    o.retain(|a| a.won || !won.iter().any(|w| (&w.name, w.year, &w.of) == (&a.name, a.year, &a.of)));
    o.sort_by_key(|a| (!a.won, Reverse(a.year)));
    o
}

impl Discover {
    /// The number a title has at Wikidata, or "".
    pub(super) fn item_of(&self, kind: Kind, name: &str, y: i32) -> Got<String> {
        let j = self.deep(&format!("open/item/{}/{}/{y}", kind as u8, same(name)), 4 * WEEK, || Ok(write(&text(self.page(kind, name, y)?.map_or(String::new(), |p| p.1)))))?;
        Ok(if let Json::Text(q) = j { q } else { String::new() }).map(|q| if is_item(&q) { q } else { String::new() })
    }

    /// What nobody has is empty.
    pub fn more(&self, kind: Kind, name: &str, y: i32) -> MoreTold {
        let mut m = MoreTold::default();
        let show = if kind == Kind::Series { self.show(name, y).ok() } else { None };
        if let Some(j) = show.as_ref().map(|s| &s.maze).filter(|j| j.int("id", 0) != 0) {
            m.state = j.text("status");
            m.on = ["network", "webChannel"].iter().filter_map(|k| j.get(k)).map(|n| n.text("name")).find(|n| !n.is_empty()).unwrap_or_default();
            let today = day(0).to_string();
            m.next = super::episodes::inside(j, "nextepisode")
                .map(|e| NextEpisode { season: e.int("season", 0), number: e.int("number", 0), name: e.text("name"), date: e.text("airdate") })
                .filter(|e| e.date >= today);
            thank(&mut m.from, "TVmaze (CC BY-SA)");
        }
        // The number at IMDb is surer than a name.
        let who = match show.map(|s| s.imdb).filter(|i| !i.is_empty()) {
            Some(i) => format!("?f wdt:P345 \"{i}\"."),
            None => match self.item_of(kind, name, y) {
                Ok(q) if !q.is_empty() => format!("VALUES ?f{{wd:{q}}}"),
                _ => return m,
            },
        };
        let facts = self.deep(&format!("more/{who}"), 4 * WEEK, || {
            let q = format!(
                "SELECT ?k ?vLabel ?a ?c ?uLabel ?pl ?plLabel WHERE{{{who}{{VALUES(?p ?k){{(wdt:P364 \"language\")(wdt:P495 \"country\")(wdt:P915 \"place\")(wdt:P144 \"after\")(wdt:P86 \"music\")(wdt:P272 \"company\")}}?f ?p ?v}}UNION\
                 {{VALUES(?p ?q ?k){{(p:P2130 psv:P2130 \"budget\")(p:P2142 psv:P2142 \"income\")}}?f ?p ?s.?s ?q ?x.?x wikibase:quantityAmount ?a;wikibase:quantityUnit ?u.MINUS{{?s wikibase:rank wikibase:DeprecatedRank}}\
                 OPTIONAL{{?u wdt:P498 ?c}}OPTIONAL{{?s pq:P3005 ?pl}}}}{LABELS}}}"
            );
            Ok(write(&self.sparql(&q)?))
        });
        for o in facts.iter().flat_map(bindings) {
            let v = label(o, "vLabel");
            let to = match value(o, "k").as_str() {
                "language" => &mut m.languages,
                "country" => &mut m.countries,
                "place" => &mut m.places,
                "after" => &mut m.after,
                "music" => &mut m.music,
                "company" => &mut m.companies,
                k @ ("budget" | "income") => {
                    let place = if value(o, "pl").ends_with("/Q13780930") { "worldwide".into() } else { label(o, "plLabel") };
                    let x =
                        Money { amount: value(o, "a").parse::<f64>().map_or(0, |a| a as i64), currency: Some(value(o, "c")).filter(|c| !c.is_empty()).unwrap_or_else(|| label(o, "uLabel")), place };
                    let l = if k == "budget" { &mut m.budget } else { &mut m.income };
                    if x.amount > 0 && !x.currency.is_empty() && !l.contains(&x) {
                        l.push(x);
                    }
                    continue;
                }
                _ => continue,
            };
            if !v.is_empty() && !to.contains(&v) {
                to.push(v);
            }
        }
        // Its own, and those its people got for it.
        let given = self.deep(&format!("awards/{who}"), 4 * WEEK, || {
            let q = format!(
                "SELECT DISTINCT ?k ?v ?vLabel ?t ?wLabel WHERE{{{who}{{?f p:P166 ?s.?s ps:P166 ?v BIND(\"won\" AS ?k)OPTIONAL{{?s pq:P1346 ?w}}}}UNION{{?f p:P1411 ?s.?s ps:P1411 ?v BIND(\"named\" AS ?k)OPTIONAL{{?s pq:P2453 ?w}}}}UNION\
                 {{?s pq:P1686 ?f;ps:P166 ?v.?w p:P166 ?s BIND(\"won\" AS ?k)}}UNION{{?s pq:P1686 ?f;ps:P1411 ?v.?w p:P1411 ?s BIND(\"named\" AS ?k)}}OPTIONAL{{?s pq:P585 ?t}}{LABELS}}}LIMIT 400"
            );
            Ok(write(&self.sparql(&q)?))
        });
        m.awards = given.iter().map(|j| awards(bindings(j))).next().unwrap_or_default();
        if facts.iter().chain(&given).any(|j| !bindings(j).is_empty()) {
            thank(&mut m.from, "Wikidata");
        }
        m
    }
}
