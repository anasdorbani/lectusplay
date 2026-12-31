//! The story of a title from Wikipedia: what it is in a sentence or two, and how it begins. Wikipedia tells the end, too, so only the first sentences are taken.

use crate::Know;
use crate::ask::{Fail, Got, Place};
use crate::tidy::{enc, sentences};

/// What the part with the story is called, in the languages of the larger Wikipedias.
const PLOTS: [&str; 44] = [
    "plot",
    "plot summary",
    "synopsis",
    "story",
    "premise",
    "summary",
    "overview",
    "résumé",
    "intrigue",
    "scénario",
    "histoire",
    "handlung",
    "inhalt",
    "argumento",
    "sinopsis",
    "trama",
    "trama principal",
    "enredo",
    "sinopse",
    "verhaal",
    "inhoud",
    "fabuła",
    "opis fabuły",
    "сюжет",
    "сюжет фильма",
    "あらすじ",
    "ストーリー",
    "剧情",
    "劇情",
    "剧情简介",
    "故事大綱",
    "줄거리",
    "konu",
    "konusu",
    "handling",
    "juoni",
    "děj",
    "cselekmény",
    "intriga",
    "acțiune",
    "القصة",
    "قصة الفيلم",
    "υπόθεση",
    "עלילה",
];

/// The empty brackets that are left where a sound or a sign was.
fn clean(s: &str) -> String {
    let mut s = s.replace(['\u{200b}', '\u{a0}'], " ");
    for (a, b) in [("(; ", "("), ("(, ", "("), (" ()", ""), (" ( )", ""), (" (;)", ""), ("()", ""), ("[ ]", "")] {
        s = s.replace(a, b);
    }
    s
}

/// Two short parts of an article: its beginning, and the beginning of the story.
fn told(article: &str) -> String {
    let (mut first, mut plot, mut inside, mut begun) = (String::new(), String::new(), false, false);
    for l in article.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(h) = l.strip_prefix("==").and_then(|l| l.strip_suffix("==")) {
            begun = true;
            // "=== Act one ===" does not end the story.
            if !h.starts_with('=') {
                if !plot.is_empty() {
                    break;
                }
                inside = PLOTS.contains(&h.trim().to_lowercase().as_str());
            }
        } else if inside && plot.chars().count() < 400 {
            plot += l;
            plot.push(' ');
        } else if !begun && first.chars().count() < 80 {
            first += l;
            first.push(' ');
        }
    }
    [sentences(&clean(&first), 300), sentences(&clean(&plot), 420)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}

impl Know {
    /// The story in this language, or "" when there is none.
    pub(crate) fn story(&self, language: &str, article: &str) -> Got<String> {
        if article.is_empty() {
            return Ok(String::new());
        }
        let base = self.at(&format!("wiki/{language}"), &format!("https://{language}.wikipedia.org"));
        let url = format!("{base}/w/api.php?action=query&format=json&formatversion=2&prop=extracts&explaintext=1&redirects=1&titles={}", enc(article));
        match self.wiki_json(&url) {
            Ok(j) => Ok(told(j["query"]["pages"][0]["extract"].as_str().unwrap_or(""))),
            Err(Fail::Gone) => Ok(String::new()),
            Err(e) => Err(e),
        }
    }
    pub(crate) fn json(&self, place: Place, url: &str, headers: &[(&str, &str)]) -> Got<serde_json::Value> {
        // What is no JSON came from something in between, such as the page of a hotel.
        serde_json::from_slice(&self.asker.ask(place, url, headers, 64 << 20)?).map_err(|_| Fail::Down(place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story() {
        let a = "Fog Signal (; Danish: Tågesignal) is a 1927 silent film about a lighthouse that nobody has seen since it was lost in a fire.\nMore of it.\n\n== Plot ==\n\n=== Act one ===\nA keeper finds a lamp. It does not go out.\n=== Act two ===\nHe takes it to sea.\n\n== Cast ==\nNobody.";
        assert_eq!(
            told(a),
            "Fog Signal (Danish: Tågesignal) is a 1927 silent film about a lighthouse that nobody has seen since it was lost in a fire.\n\nA keeper finds a lamp. It does not go out. He takes it to sea."
        );
        assert_eq!(told("Nur dies.\n== Handlung ==\nEr geht."), "Nur dies.\n\nEr geht.");
        assert_eq!(told(""), "");
        assert_eq!(told("== Plot =="), "");
    }
}
