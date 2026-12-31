//! Pictures from Wikimedia Commons, only those that anybody may show, each with its licence and maker.

use crate::ask::{Fail, Got};
use crate::data::MANY;
use crate::item::Item;
use crate::tidy::{enc, unmarked};
use crate::{Know, Look, Picture};
use serde_json::Value;
use std::collections::HashMap;

/// Wikimedia only makes pictures of some widths; these are among them.
const PEOPLE: u32 = 330;
const UPRIGHT: u32 = 960;
const WIDE: u32 = 1920;
/// Until about then a still of a film was published without a claim, and is a still and not a snapshot from a premiere.
const OLD: i32 = 1965;

fn is_poster(file: &str) -> bool {
    const WORDS: [&str; 11] = ["poster", "plakat", "affiche", "cartel ", "locandina", "one sheet", "onesheet", "плакат", "афиша", "ポスター", "manifesto"];
    let f = file.to_lowercase();
    WORDS.iter().any(|w| f.contains(w)) && !f.contains("ai generated") && !f.contains("ai-generated")
}
/// "pd", "cc0", "cc-by-4.0", "cc-by-sa-3.0-de"; not "cc-by-nc-2.0", "gfdl", "fair use".
fn is_free(licence: &str) -> bool {
    let l = licence.to_lowercase();
    let word = |p: &str| l == p || l.strip_prefix(p).is_some_and(|r| r.starts_with('-'));
    (word("pd") || word("cc-pd") || l.starts_with("cc0") || word("cc-zero") || word("cc-by")) && !l.split('-').any(|p| p == "nc" || p == "nd")
}

/// One file, or None when it is not free or no picture.
fn picture(info: &Value) -> Option<Picture> {
    let (x, text) = (&info["extmetadata"], |j: &Value| unmarked(j["value"].as_str().unwrap_or("")));
    if !is_free(&text(&x["License"])) || !info["mime"].as_str().is_some_and(|m| m.starts_with("image/")) {
        return None;
    }
    let at = info["thumburl"].as_str()?.split('?').next()?.to_string();
    let short = text(&x["LicenseShortName"]);
    // The name for an unknown one stands there twice.
    let artist = Some(text(&x["Artist"])).filter(|a| !a.starts_with("Unknown")).unwrap_or_default().chars().take(80).collect::<String>();
    let credit = [artist.as_str(), short.as_str(), "Wikimedia Commons"].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    // One that is smaller than what was asked for comes as it is, though the answer says otherwise.
    let made = at.contains("px-");
    let size = |a: &str, b: &str| info[if made { a } else { b }].as_u64().unwrap_or(0) as u32;
    Some(Picture { wide: size("thumbwidth", "width"), high: size("thumbheight", "height"), at, credit, ..Default::default() })
}
/// The same picture not wider than this.
fn smaller(mut p: Picture, wide: u32) -> Picture {
    let from = format!("/{}px-", p.wide);
    if p.wide > wide && p.at.contains(&from) {
        p.at = p.at.replace(&from, &format!("/{wide}px-"));
        p.high = (p.high as u64 * wide as u64 / p.wide as u64) as u32;
        p.wide = wide;
    }
    p
}

/// What a file can be used for, from the property of the film that names it: P3383 a poster, P154 a logo, P18 any picture, P373 one of its category or below.
fn used(file: &str, p: Picture, property: &str, old: bool) -> Option<Picture> {
    let small = file.to_lowercase();
    let drawn = small.ends_with(".svg") || small.ends_with(".png");
    let upright = p.high > p.wide;
    let votes = match property {
        "P3383" => 9.0,
        "P18" => 7.0,
        "P154" => 6.0,
        // Most posters are two wide and three high; the others are parts and leaflets.
        _ if (0.62..0.78).contains(&(p.wide as f32 / p.high.max(1) as f32)) && p.high > 700 => 5.0,
        _ => 4.0,
    };
    let look = if is_poster(file) || property == "P3383" {
        if upright { Look::Poster } else { Look::Thumb }
    } else if drawn && (property == "P154" || small.contains("logo")) {
        Look::Logo
    } else if old && !drawn && p.wide >= 700 && p.wide as f32 >= p.high as f32 * 1.2 {
        Look::Backdrop
    } else {
        return None;
    };
    let p = if upright || look == Look::Logo { smaller(p, UPRIGHT) } else { p };
    Some(Picture { look, votes, ..p })
}

impl Know {
    fn commons(&self, question: &str, wide: u32) -> Got<Vec<(String, Picture)>> {
        Ok(self.commons_pages(question, "imageinfo", wide)?.into_iter().filter_map(|(page, p)| Some((page["title"].as_str()?.strip_prefix("File:")?.to_string(), p))).collect())
    }
    fn commons_pages(&self, question: &str, prop: &str, wide: u32) -> Got<Vec<(Value, Picture)>> {
        let q = format!(
            "{}/w/api.php?action=query&format=json&formatversion=2&prop={prop}&iiprop=url%7Csize%7Cmime%7Cextmetadata&iiextmetadatafilter=Artist%7CLicenseShortName%7CLicense&iiurlwidth={wide}&{question}",
            self.at("commons", "https://commons.wikimedia.org")
        );
        let j = match self.wiki_json(&q) {
            Err(Fail::Gone) => return Ok(vec![]),
            j => j?,
        };
        Ok(j["query"]["pages"].as_array().into_iter().flatten().filter_map(|p| Some((p.clone(), picture(&p["imageinfo"][0])?))).collect())
    }

    /// These files by their names, as many at once as fit in an address.
    fn files(&self, l: &[String], wide: u32) -> Got<HashMap<String, Picture>> {
        let mut o = HashMap::new();
        let mut parts: Vec<(usize, String)> = vec![];
        {
            let had = self.files.lock().unwrap_or_else(|e| e.into_inner());
            for f in l.iter().filter(|f| !f.is_empty() && !f.contains('|')) {
                if let Some(p) = had.get(&(wide, f.clone())) {
                    o.extend(p.clone().map(|p| (f.clone(), p)));
                    continue;
                }
                let f = format!("File%3A{}", enc(f));
                match parts.last_mut() {
                    Some((n, s)) if *n < MANY && s.len() + f.len() < 6000 => {
                        *n += 1;
                        *s += &format!("%7C{f}");
                    }
                    _ => parts.push((1, f)),
                }
            }
        }
        for (_, titles) in parts {
            o.extend(self.commons(&format!("titles={titles}"), wide)?);
        }
        let mut had = self.files.lock().unwrap_or_else(|e| e.into_inner());
        if had.len() > 20_000 {
            had.clear();
        }
        had.extend(l.iter().map(|f| ((wide, f.clone()), o.get(f).cloned())));
        Ok(o)
    }
    pub(crate) fn portraits(&self, l: &[String]) -> Got<HashMap<String, Picture>> {
        self.files(l, PEOPLE)
    }

    /// Posters, stills and logos of these titles, in their order: the files their items name. From level 2 on also what lies in their categories, and at 3 below those,
    /// for those without a poster; the last is a question for each.
    pub(crate) fn posters(&self, l: &[(&Item, i32)], level: u8) -> Got<Vec<Vec<Picture>>> {
        let named = |i: &Item| -> Vec<(String, &str)> {
            [("P3383", 3), ("P18", 2), ("P154", 1)].into_iter().flat_map(|(p, most)| i.all(p).into_iter().take(most).map(move |c| (c.value.replace('_', " "), p))).collect()
        };
        let files = self.files(&l.iter().flat_map(|(i, _)| named(i)).map(|f| f.0).collect::<Vec<_>>(), WIDE)?;
        let old = |year: i32| (1..OLD).contains(&year);
        let mut all: Vec<Vec<Picture>> = l.iter().map(|(i, year)| named(i).into_iter().filter_map(|(f, p)| used(&f, files.get(&f)?.clone(), p, old(*year))).collect()).collect();
        let without = |o: &[Picture]| !o.iter().any(|p| p.look == Look::Poster);
        let add = |o: &mut Vec<Picture>, more: &[(String, Picture)], year: i32| {
            for p in more.iter().filter(|(f, _)| is_poster(f)).filter_map(|(f, p)| used(f, p.clone(), "P373", old(year))) {
                if !o.iter().any(|h| h.at == p.at) {
                    o.push(p);
                }
            }
        };
        if level >= 2 {
            let ask: Vec<String> = l.iter().zip(&all).filter(|(_, o)| without(o)).filter_map(|((i, _), _)| i.one("P373").map(String::from)).collect();
            let had = self.in_categories(&ask)?;
            for ((i, year), o) in l.iter().zip(&mut all).filter(|(_, o)| without(o)) {
                add(o, i.one("P373").and_then(|c| had.get(c)).map_or(&[], |v| v), *year);
            }
        }
        if level >= 3 {
            for ((i, year), o) in l.iter().zip(&mut all).filter(|(_, o)| without(o)) {
                let Some(c) = i.one("P373") else { continue };
                let q = format!("deepcategory:\"{}\" poster OR plakat OR affiche", c.replace('"', ""));
                add(o, &self.commons(&format!("generator=search&gsrnamespace=6&gsrlimit=30&gsrsearch={}", enc(&q)), WIDE)?, *year);
            }
        }
        for o in &mut all {
            o.sort_by(|a, b| b.votes.total_cmp(&a.votes));
            o.truncate(12);
        }
        Ok(all)
    }

    /// Posters that lie in these categories themselves, a dozen of categories with one question.
    fn in_categories(&self, l: &[String]) -> Got<HashMap<String, Vec<(String, Picture)>>> {
        let mut o: HashMap<String, Vec<(String, Picture)>> = HashMap::new();
        let l: Vec<&String> = l.iter().filter(|c| !c.contains(['"', '|'])).collect();
        for l in l.chunks(12) {
            let (names, ask) = (l.iter().map(|c| c.replace('_', " ")).collect::<Vec<_>>(), l.iter().map(|c| format!("Category%3A{}", enc(c))).collect::<Vec<_>>().join("%7C"));
            let q = format!("incategory:\"{}\" poster OR plakat OR affiche", names.join("|"));
            let q = format!("generator=search&gsrnamespace=6&gsrlimit=50&gsrsearch={}&cllimit=500&clcategories={ask}", enc(&q));
            for (page, p) in self.commons_pages(&q, "imageinfo%7Ccategories", WIDE)? {
                let Some(file) = page["title"].as_str().and_then(|t| t.strip_prefix("File:")) else { continue };
                for c in page["categories"].as_array().into_iter().flatten().filter_map(|c| c["title"].as_str()?.split_once(':')) {
                    if let Some(i) = names.iter().position(|n| n == c.1) {
                        o.entry(l[i].clone()).or_default().push((file.to_string(), p.clone()));
                    }
                }
            }
        }
        Ok(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licences() {
        assert!(["pd", "cc0", "cc-by-4.0", "cc-by-sa-3.0-de", "pd-old", "CC-BY-SA-4.0", "cc-by-sa"].iter().all(|l| is_free(l)));
        assert!(!["", "cc-by-nc-2.0", "cc-by-nc-sa-4.0", "cc-by-nd-4.0", "gfdl", "fair use", "pdx", "copyrighted"].iter().any(|l| is_free(l)));
    }

    #[test]
    fn uses() {
        let p = |wide, high| Picture { at: format!("https://x.test/{wide}px-a.jpg"), wide, high, ..Default::default() };
        let look = |f: &str, p, from: &str, old| used(f, p, from, old).map(|p| (p.look, p.wide, p.high));
        assert_eq!(look("A poster.jpg", p(1920, 2880), "P18", true), Some((Look::Poster, 960, 1440)));
        assert_eq!(look("Something.jpg", p(500, 700), "P3383", false), Some((Look::Poster, 500, 700)));
        assert_eq!(look("Plakat.jpg", p(1400, 1000), "P3383", true), Some((Look::Thumb, 1400, 1000)));
        assert_eq!(look("Night logo.svg", p(1920, 800), "P18", false), Some((Look::Logo, 960, 400)));
        assert_eq!(look("Still.jpg", p(1200, 900), "P18", true), Some((Look::Backdrop, 1200, 900)));
        assert_eq!(look("Premiere.jpg", p(1200, 900), "P18", false), None);
        assert_eq!(look("The market.jpg", p(900, 1200), "P18", true), None, "a photo of a place is no poster");
    }
}
