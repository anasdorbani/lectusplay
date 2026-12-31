//! Somebody of a film or show: their life, awards and works, from Wikidata and Wikipedia, with a free picture.
use super::mark::thank;
use super::more::{LABELS, awards, is_item, label};
use super::*;

const MONTH: u64 = 30 * 2 * HALF_DAY;

/// A film or show they had a part in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    pub kind: Kind,
    pub name: String,
    pub year: i32,
    /// Whom they play, or "".
    pub part: String,
    /// "Actor", "Voice", "Director", "Writer", "Creator", "Composer", "Producer".
    pub jobs: Vec<String>,
    /// Only those that were asked for before; none is fetched for this.
    pub marks: Vec<Mark>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersonTold {
    pub name: String,
    /// True when the known title or the day of birth says that it is this one. Otherwise it is the only one of this name who works in film.
    pub sure: bool,
    /// "1908-03-17", "1908-03" or "1908", as exact as it is known.
    pub born: String,
    pub born_in: String,
    pub died: String,
    pub died_in: String,
    pub about: String,
    pub jobs: Vec<String>,
    pub awards: Vec<Award>,
    /// The best known first.
    pub works: Vec<Work>,
    pub picture: String,
    /// Who made the picture and its licence: to be shown with it.
    pub credit: String,
    pub from: Vec<String>,
}

/// For between the quotes of a question.
fn quoted(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(120).flat_map(|c| if c == '"' || c == '\\' { vec!['\\', c] } else { vec![c] }).collect()
}
/// A day as exact as Wikidata knows it.
fn exact(o: &Json) -> String {
    let v = value(o, "v");
    let most = match value(o, "x").as_str() {
        "11" => 10,
        "10" => 7,
        "9" => 4,
        _ => return String::new(),
    };
    if v.starts_with(|c: char| c.is_ascii_digit()) { v.get(..most).unwrap_or("").into() } else { String::new() }
}
/// Whole paragraphs, not too many; of a very long first one its sentences.
fn short(s: &str) -> String {
    let mut o = String::new();
    for p in s.split('\n').map(str::trim).filter(|p| !p.is_empty()) {
        if o.is_empty() {
            let cut = first(p, 900);
            o = if cut.len() == p.len() { p.into() } else { cut.rfind(". ").map_or(cut, |i| &cut[..=i]).into() };
        } else if o.chars().count() + p.chars().count() < 900 {
            o = format!("{o}\n\n{p}");
        } else {
            break;
        }
    }
    o
}

impl Discover {
    /// Whose number it is at Wikidata, and whether that is sure; "" for nobody, or when several could be meant.
    fn who(&self, name: &str, kind: Kind, work: &str, y: i32) -> Got<(String, bool)> {
        let j = self.deep(&format!("person/{}/{}/{}/{y}", same(name), kind as u8, same(work)), MONTH, || {
            let done = |q: &str, sure: bool| Ok(write(&object([("q", text(q.rsplit('/').next().unwrap_or(""))), ("sure", Json::Bool(sure))])));
            let item = if work.is_empty() { String::new() } else { self.item_of(kind, work, y)? };
            if !item.is_empty() {
                let q = format!("SELECT DISTINCT ?p ?l WHERE{{wd:{item} wdt:P161|wdt:P725|wdt:P57|wdt:P58|wdt:P170|wdt:P86|wdt:P162 ?p.?p rdfs:label|skos:altLabel ?l FILTER(lang(?l) IN(\"en\",\"mul\"))}}");
                let j = self.sparql(&q)?;
                let mut l: Vec<String> = bindings(&j).iter().filter(|o| same(&value(o, "l")) == same(name)).map(|o| value(o, "p")).collect();
                l.sort();
                l.dedup();
                if let [q] = &l[..] {
                    return done(q, true);
                }
            }
            // Not named there: those of this name who work in film and television.
            let n = quoted(name);
            let q = format!(
                "SELECT DISTINCT ?p ?b WHERE{{VALUES ?l{{\"{n}\"@en \"{n}\"@mul}}VALUES ?o{{wd:Q33999 wd:Q10800557 wd:Q10798782 wd:Q2259451 wd:Q2405480 wd:Q2526255 wd:Q28389 wd:Q3282637 wd:Q36834 wd:Q245068}}\
                 ?p rdfs:label|skos:altLabel ?l;wdt:P31 wd:Q5;wdt:P106 ?o.OPTIONAL{{?p wdt:P569 ?b}}}}"
            );
            let j = self.sparql(&q)?;
            let l = bindings(&j);
            if kind == Kind::Series
                && !work.is_empty()
                && let Ok(s) = self.show(work, y)
            {
                let cast = list(super::episodes::inside(&s.maze, "cast")).iter().filter_map(|c| c.get("person"));
                let born: Vec<String> = cast.filter(|p| same(&p.text("name")) == same(name)).map(|p| p.text("birthday")).filter(|b| b.len() == 10).collect();
                if let Some(o) = l.iter().find(|o| born.iter().any(|b| value(o, "b").starts_with(b.as_str()))) {
                    return done(&value(o, "p"), true);
                }
            }
            let mut all: Vec<String> = l.iter().map(|o| value(o, "p")).collect();
            all.sort();
            all.dedup();
            // Nobody works in a film before being born.
            let late = l.iter().any(|o| y > 0 && year(&value(o, "b")) >= y);
            if let ([q], false) = (&all[..], late) { done(q, false) } else { done("", false) }
        })?;
        Ok((Some(j.text("q")).filter(|q| is_item(q)).unwrap_or_default(), j.text("sure") == "true"))
    }

    /// Somebody, found by a title they had a part in. None when it is not clear who is meant.
    pub fn person(&self, name: &str, kind: Kind, work: &str, y: i32) -> Option<PersonTold> {
        let (q, sure) = self.who(name, kind, work, y).ok().filter(|w| !w.0.is_empty())?;
        let mut p = PersonTold { name: name.into(), sure, ..Default::default() };
        let (life, works) = std::thread::scope(|t| {
            let a = t.spawn(|| self.life(&q));
            let b = t.spawn(|| self.works(&q));
            (a.join().ok().and_then(Got::ok), b.join().ok().and_then(Got::ok))
        });
        let (mut page, mut file, mut given) = (String::new(), String::new(), vec![]);
        for o in life.iter().flat_map(bindings) {
            let l = label(o, "vLabel");
            match value(o, "k").as_str() {
                "job" if !l.is_empty() && !p.jobs.contains(&l) => p.jobs.push(l),
                "bornin" if p.born_in.is_empty() => p.born_in = l,
                "diedin" if p.died_in.is_empty() => p.died_in = l,
                "born" if exact(o).len() > p.born.len() => p.born = exact(o),
                "died" if exact(o).len() > p.died.len() => p.died = exact(o),
                "picture" if file.is_empty() => file = value(o, "v"),
                "page" => page = value(o, "v"),
                "name" if !value(o, "v").is_empty() => p.name = value(o, "v"),
                "won" | "named" => given.push(o.clone()),
                _ => {}
            }
        }
        p.awards = awards(&given);
        p.works = works.iter().flat_map(|j| self.sorted_works(bindings(j))).collect();
        if life.is_some() || works.is_some() {
            thank(&mut p.from, "Wikidata");
        }
        if let Ok(s) = self.story(&page)
            && !s.is_empty()
        {
            p.about = s;
            thank(&mut p.from, "Wikipedia (CC BY-SA)");
        }
        if let Ok((at, credit)) = self.portrait(&file)
            && !at.is_empty()
        {
            (p.picture, p.credit) = (at, credit);
            thank(&mut p.from, "Wikimedia Commons");
        }
        Some(p)
    }

    fn life(&self, q: &str) -> Got<Json> {
        self.deep(&format!("person/{q}/life"), MONTH, || {
            let time = |p: &str, k: &str| format!("{{wd:{q} p:{p} ?s.?s a wikibase:BestRank;psv:{p} ?z.?z wikibase:timeValue ?v;wikibase:timePrecision ?x BIND(\"{k}\" AS ?k)}}");
            let one = |p: &str, k: &str| format!("{{wd:{q} wdt:{p} ?v BIND(\"{k}\" AS ?k)}}");
            let prize = |p: &str, k: &str| format!("{{wd:{q} p:{p} ?s.?s ps:{p} ?v BIND(\"{k}\" AS ?k)OPTIONAL{{?s pq:P585 ?t}}OPTIONAL{{?s pq:P1686 ?w}}}}");
            let name = format!("{{wd:{q} rdfs:label ?v FILTER(lang(?v)=\"en\")BIND(\"name\" AS ?k)}}");
            // The name of the article comes as a label, for its address has it with signs.
            let page = format!("{{?a schema:about wd:{q};schema:isPartOf <https://en.wikipedia.org/>;schema:name ?v BIND(\"page\" AS ?k)}}");
            let all = [
                one("P106", "job"),
                one("P19", "bornin"),
                one("P20", "diedin"),
                time("P569", "born"),
                time("P570", "died"),
                one("P18", "picture"),
                page,
                name,
                prize("P166", "won"),
                prize("P1411", "named"),
            ];
            Ok(write(&self.sparql(&format!("SELECT DISTINCT ?k ?v ?vLabel ?x ?t ?wLabel WHERE{{{}{LABELS}}}LIMIT 600", all.join("UNION")))?))
        })
    }
    fn works(&self, q: &str) -> Got<Json> {
        self.deep(&format!("person/{q}/works"), MONTH, || {
            // The space before a dot matters: "wd:Q1.OPTIONAL" is a name.
            let ask = format!(
                "SELECT ?w ?wLabel ?j ?n ?d ?part ?isLabel WHERE{{{{SELECT ?w ?j ?n WHERE{{VALUES ?j{{wdt:P161 wdt:P725 wdt:P57 wdt:P58 wdt:P170 wdt:P86 wdt:P162}}?w ?j wd:{q};wikibase:sitelinks ?n}}ORDER BY DESC(?n)LIMIT 80}}\
                 OPTIONAL{{?w wdt:P31 ?is}}OPTIONAL{{?w wdt:P577|wdt:P580 ?d}}\
                 OPTIONAL{{?w p:P161|p:P725 ?s.?s ps:P161|ps:P725 wd:{q} . OPTIONAL{{?s pq:P4633 ?r1}}OPTIONAL{{?s pq:P453/rdfs:label ?r2 FILTER(lang(?r2)=\"en\")}}BIND(COALESCE(?r1,?r2)AS ?part)}}{LABELS}}}"
            );
            Ok(write(&self.sparql(&ask)?))
        })
    }
    /// One work for all its rows, with the first year it was shown.
    fn sorted_works(&self, l: &[Json]) -> Vec<Work> {
        let mut o: Vec<(String, i32, Work)> = vec![];
        for x in l {
            let (q, name, is) = (value(x, "w"), label(x, "wLabel"), value(x, "isLabel").to_lowercase());
            let job = match value(x, "j").rsplit('/').next() {
                Some("P161") => "Actor",
                Some("P725") => "Voice",
                Some("P57") => "Director",
                Some("P58") => "Writer",
                Some("P170") => "Creator",
                Some("P86") => "Composer",
                Some("P162") => "Producer",
                _ => continue,
            };
            let kind = if is.contains("episode") || is.contains("season") || is.contains("film series") || is.contains("trilogy") {
                continue;
            } else if is.contains("series") || is.contains("television program") || is.contains("sitcom") {
                Kind::Series
            } else if is.contains("film") || is.contains("movie") {
                Kind::Movie
            } else {
                continue; // a play, a song, a game
            };
            if name.is_empty() {
                continue;
            }
            let i = o.iter().position(|w| w.0 == q).unwrap_or_else(|| {
                o.push((q, value(x, "n").parse().unwrap_or(0), Work { kind, name, ..Default::default() }));
                o.len() - 1
            });
            let w = &mut o[i].2;
            let y = year(&value(x, "d"));
            if y > 0 && (w.year == 0 || y < w.year) {
                w.year = y;
            }
            if w.part.is_empty() {
                w.part = value(x, "part");
            }
            if !w.jobs.iter().any(|j| j == job) {
                w.jobs.push(job.into());
            }
        }
        o.sort_by_key(|w| Reverse(w.1));
        for (_, _, w) in &mut o {
            w.marks = self.marks(w.kind, &w.name, w.year).into_iter().map(|(from, mark)| Mark::new(&from, mark, 0)).collect();
        }
        o.into_iter().map(|w| w.2).collect()
    }

    /// The beginning of an article.
    fn story(&self, page: &str) -> Got<String> {
        if page.is_empty() {
            return Ok(String::new());
        }
        let j = self.deep(&format!("wiki/begin/{page}"), MONTH, || {
            self.text(&format!("{}/w/api.php?action=query&format=json&formatversion=2&redirects=1&prop=extracts&exintro=1&explaintext=1&titles={}", self.wiki(), enc(page)), 25)
        })?;
        Ok(short(&list(j.get("query").and_then(|q| q.get("pages"))).first().map_or(String::new(), |p| p.text("extract"))))
    }
    /// A picture at Commons and whom to name for it. Only free ones: one without a licence we know is not shown.
    fn portrait(&self, address: &str) -> Got<(String, String)> {
        // "http://commons.wikimedia.org/wiki/Special:FilePath/Some%20name.jpg"
        let Some(name) = address.split_once("Special:FilePath/").map(|x| x.1).filter(|n| !n.is_empty()) else { return Ok(Default::default()) };
        let j = self.deep(&format!("commons/{name}"), MONTH, || {
            let at = self.at("commons", "https://commons.wikimedia.org");
            self.text(&format!("{at}/w/api.php?action=query&format=json&formatversion=2&prop=imageinfo&iiprop=url%7Cextmetadata&iiurlwidth=500&titles=File:{name}"), 25)
        })?;
        let Some(i) = list(j.get("query").and_then(|q| q.get("pages"))).first().and_then(|p| list(p.get("imageinfo")).first()) else { return Ok(Default::default()) };
        let said = |k: &str| i.get("extmetadata").and_then(|e| e.get(k)).map_or(String::new(), |x| unmarked(&x.text("value")).split_whitespace().collect::<Vec<_>>().join(" "));
        // Without the words that tell them where it was seen.
        let (at, licence) = (whole(i.text("thumburl").split('?').next().unwrap_or("")), said("LicenseShortName"));
        let l = licence.to_lowercase();
        if at.is_empty() || !["public domain", "cc0", "cc by", "cc-by", "pd", "no restrictions"].iter().any(|f| l.starts_with(f)) {
            return Ok(Default::default());
        }
        let credit = [first(&said("Artist"), 100).to_string(), licence, "Wikimedia Commons".into()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        Ok((at, credit))
    }
}
