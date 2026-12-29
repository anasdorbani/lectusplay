//! From which age films are, for the limits the admin sets: the ratings of the German FSK and of the MPA, as Wikidata has them. One list for everybody, so nobody outside learns a title.
use super::*;
use crate::Ages;

/// Property, rating, age.
const RATINGS: [(&str, &str, u8); 10] = [
    ("P1981", "Q20644794", 0),
    ("P1981", "Q20644795", 6),
    ("P1981", "Q20644796", 12),
    ("P1981", "Q20644797", 16),
    ("P1981", "Q20644798", 18),
    ("P1657", "Q18665330", 0),
    ("P1657", "Q18665334", 7),
    ("P1657", "Q18665339", 13),
    ("P1657", "Q18665344", 16),
    ("P1657", "Q18665349", 18),
];

impl Discover {
    /// All ages that are known. Without `fetch` nobody is asked, and what was kept counts however old it is.
    pub fn ages(&self, fetch: bool) -> Ages {
        let mut a = Ages::default();
        for (p, q, age) in RATINGS {
            let got = self.kept(&format!("ages/{p}/{q}"), 5 * WEEK, fetch, || {
                let j = self.sparql(&format!("SELECT ?l (YEAR(MIN(?d)) AS ?y) WHERE{{?f wdt:{p} wd:{q};wdt:P577 ?d;rdfs:label ?l. FILTER(lang(?l) IN(\"en\",\"fr\",\"de\"))}} GROUP BY ?f ?l"))?;
                let of = |b: &Json, k: &str| b.get(k).map_or(String::new(), |x| x.text("value"));
                Ok(list(j.get("results").and_then(|r| r.get("bindings"))).iter().map(|b| format!("{}\t{}\n", of(b, "y"), of(b, "l").replace(['\n', '\t'], " "))).collect())
            });
            for l in got.ok().flatten().unwrap_or_default().lines() {
                if let Some((y, name)) = l.split_once('\t') {
                    a.add(name, y.parse().unwrap_or(0), age);
                }
            }
        }
        a
    }
}
