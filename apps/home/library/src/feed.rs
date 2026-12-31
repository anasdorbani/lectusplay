//! What a podcast says of itself: RSS with the fields of iTunes, as people really write it. And OPML, a list of podcasts.

use crate::xml::{self, Node, unescape};
use serde::{Deserialize, Serialize};

/// Older ones are left out: some podcasts have thousands, and nobody scrolls that far.
const MOST: usize = 2000;
/// Longer texts are whole transcripts.
const LONGEST: usize = 6000;
/// What an episode can be, by the end of its address.
const ENDS: [&str; 12] = ["mp3", "m4a", "m4b", "aac", "ogg", "oga", "opus", "flac", "wav", "mp4", "m4v", "mov"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feed {
    pub title: String,
    pub about: String,
    pub author: String,
    pub genres: Vec<String>,
    /// Not for children, all of it.
    pub explicit: bool,
    pub picture: String,
    /// It ended: there will be nothing new.
    pub complete: bool,
    /// How often it wants to be asked at most, in minutes; 0 when it does not say.
    pub every: u32,
    /// Where it is now, when it moved.
    pub moved: String,
    /// The newest first.
    pub episodes: Vec<Episode>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Episode {
    /// Its number in the library; the feed knows nothing of it.
    pub id: String,
    /// What the podcast calls it; that stays when all else changes.
    pub key: String,
    pub title: String,
    pub about: String,
    /// Seconds since 1970, 0 when it does not say.
    pub at: i64,
    pub minutes: u32,
    pub season: Option<i32>,
    pub number: Option<i32>,
    pub explicit: bool,
    pub url: String,
    pub size: u64,
    /// "mp3"
    pub end: String,
}

/// Text without the marks of HTML.
pub fn plain(s: &str) -> String {
    let mut o = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        o.push_str(&rest[..i]);
        rest = &rest[i..];
        // "5 < 6" is no mark.
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!') {
            o.push('<');
            rest = &rest[1..];
            continue;
        }
        // Without an end here there is none further on either, and nobody looks for it again at every "<".
        let Some(e) = rest.find('>') else { break };
        let tag = rest[1..e].trim_start_matches('/').to_lowercase();
        let tag = tag.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        if ["p", "br", "li", "div", "ul", "ol", "h1", "h2", "h3"].contains(&tag) {
            o.push('\n');
        }
        rest = &rest[e + 1..];
    }
    o.push_str(rest);
    let o = unescape(&o);
    let lines: Vec<String> = o.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect();
    lines.join("\n").chars().take(LONGEST).collect()
}
fn yes(s: Option<&str>) -> bool {
    s.is_some_and(|s| ["yes", "true", "explicit"].contains(&s.trim().to_lowercase().as_str()))
}
/// "1:02:03", "62:03" or "3723", in minutes.
fn minutes(s: &str) -> u32 {
    let l: Vec<&str> = s.trim().split(':').collect();
    let seconds = if l.len() > 3 { None } else { l.iter().try_fold(0u64, |a, p| a.checked_mul(60)?.checked_add(p.trim().split('.').next()?.parse().ok()?)) };
    seconds.map_or(0, |s| s.div_ceil(60).min(6000) as u32)
}
/// "Tue, 04 Mar 2025 06:00:00 +0100", or as computers write it.
pub fn time(s: &str) -> i64 {
    let s = s.trim();
    let mail = jiff::fmt::rfc2822::DateTimeParser::new().relaxed_weekday(true).parse_timestamp(s).ok();
    mail.or_else(|| s.parse().ok()).map_or(0, |t| t.as_second().max(0))
}
/// The end of a file name in an address, or what its server calls it.
fn end_of(url: &str, kind: &str) -> Option<&'static str> {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let end = path.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|x| x.1.to_lowercase()).unwrap_or_default();
    let known = ENDS.iter().find(|e| **e == end).copied();
    known.or(match kind.split(';').next().unwrap_or("").trim().to_lowercase().as_str() {
        "audio/mpeg" | "audio/mp3" | "audio/mpeg3" => Some("mp3"),
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" => Some("m4a"),
        "audio/aac" => Some("aac"),
        "audio/ogg" => Some("ogg"),
        "audio/opus" => Some("opus"),
        "audio/flac" => Some("flac"),
        "video/mp4" | "video/x-m4v" => Some("mp4"),
        "video/quicktime" => Some("mov"),
        _ => None,
    })
}
pub fn is_web(s: &str) -> bool {
    let s = s.trim().to_lowercase();
    s.len() < 4096 && (s.starts_with("http://") || s.starts_with("https://"))
}

fn episode(n: &Node) -> Option<Episode> {
    let e = n.all("enclosure").find(|e| is_web(e.mark("url")) && end_of(e.mark("url"), e.mark("type")).is_some())?;
    let url = e.mark("url").trim().to_string();
    let title = plain(n.text_of(&["title", "itunes:title"]).unwrap_or(""));
    let at = n.text_of(&["pubdate", "dc:date"]).map_or(0, time);
    let whole = |k: &str| n.text_of(&[k]).and_then(|t| t.parse::<i32>().ok()).filter(|n| (0..100_000).contains(n));
    Some(Episode {
        key: n.text_of(&["guid"]).unwrap_or(&url).trim().chars().take(1000).collect(),
        title: if title.is_empty() { "Episode".into() } else { title.chars().take(300).collect() },
        about: plain(n.text_of(&["description", "content:encoded", "itunes:summary", "itunes:subtitle"]).unwrap_or("")),
        at,
        minutes: n.text_of(&["itunes:duration"]).map_or(0, minutes),
        season: whole("itunes:season").filter(|s| *s > 0),
        number: whole("itunes:episode").filter(|s| *s > 0),
        explicit: yes(n.text_of(&["itunes:explicit"])),
        end: end_of(&url, e.mark("type"))?.into(),
        size: e.mark("length").trim().parse().unwrap_or(0),
        url,
        ..Episode::default()
    })
}

/// None when it is no podcast.
pub fn read(b: &[u8]) -> Option<Feed> {
    let l = xml::read(&crate::nfo::text_of(b));
    let c = l.iter().find(|n| n.name == "rss")?.all("channel").next()?;
    // Some hold a list of a list.
    let mut genres: Vec<String> = vec![];
    for g in c.all("itunes:category").flat_map(|g| std::iter::once(g).chain(g.all("itunes:category"))) {
        let g = g.mark("text").trim().to_string();
        if !g.is_empty() && g.len() < 60 && !genres.contains(&g) && genres.len() < 6 {
            genres.push(g);
        }
    }
    let count = |k: &str| c.text_of(&[k]).and_then(|t| t.trim().parse::<u32>().ok()).unwrap_or(0);
    let period = match c.text_of(&["sy:updateperiod"]).map(|p| p.trim().to_lowercase()).as_deref() {
        Some("hourly") => 60,
        Some("daily") => 1440,
        Some("weekly" | "monthly" | "yearly") => 7 * 1440,
        _ => 0,
    };
    let picture = c.all("itunes:image").map(|i| i.mark("href")).find(|h| is_web(h)).or_else(|| c.all("image").find_map(|i| i.text_of(&["url"])).filter(|h| is_web(h))).unwrap_or("");
    let mut episodes: Vec<Episode> = c.all("item").filter_map(episode).collect();
    let mut had = std::collections::HashSet::new();
    episodes.retain(|e| had.insert(e.key.clone()));
    // Those without a day stay where they stand.
    episodes.sort_by_key(|e| std::cmp::Reverse(e.at));
    episodes.truncate(MOST);
    let title = plain(c.text_of(&["title", "itunes:title"]).unwrap_or(""));
    if title.is_empty() && episodes.is_empty() {
        return None;
    }
    Some(Feed {
        title: if title.is_empty() { "Podcast".into() } else { title.chars().take(200).collect() },
        about: plain(c.text_of(&["description", "itunes:summary", "itunes:subtitle"]).unwrap_or("")),
        author: plain(c.text_of(&["itunes:author", "managingeditor"]).unwrap_or("")).chars().take(200).collect(),
        genres,
        explicit: yes(c.text_of(&["itunes:explicit"])),
        picture: picture.trim().into(),
        complete: c.text_of(&["itunes:complete"]).is_some_and(|t| t.trim().eq_ignore_ascii_case("yes")),
        every: count("ttl").max(period / count("sy:updatefrequency").max(1)),
        moved: c.text_of(&["itunes:new-feed-url"]).filter(|u| is_web(u)).unwrap_or("").trim().into(),
        episodes,
    })
}

/// The podcasts of an OPML file: address and name.
pub fn opml(b: &[u8]) -> Vec<(String, String)> {
    fn all(n: &Node, to: &mut Vec<(String, String)>) {
        let url = n.mark("xmlurl").trim();
        if n.name == "outline" && is_web(url) && !to.iter().any(|x| x.0 == url) {
            let name = [n.mark("title"), n.mark("text")].into_iter().find(|t| !t.trim().is_empty()).unwrap_or(""); // it says its name itself, once it was read
            to.push((url.into(), name.trim().chars().take(200).collect()));
        }
        n.kids.iter().for_each(|k| all(k, to));
    }
    let mut l = vec![];
    xml::read(&crate::nfo::text_of(b)).iter().for_each(|n| all(n, &mut l));
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_people_write_it() {
        let f = read(
            br#"<?xml version="1.0"?><rss version="2.0"><channel><title>The Fog Hour</title><description><![CDATA[<p>About fog.</p><p>And <b>lamps</b> &amp; boats.</p>]]></description>
            <itunes:author>Ada Example</itunes:author><itunes:explicit>false</itunes:explicit><itunes:category text="Society &amp; Culture"><itunes:category text="Places"/></itunes:category><itunes:image href="https://x.example/c.jpg"/>
            <ttl>90</ttl><sy:updatePeriod>daily</sy:updatePeriod><sy:updateFrequency>4</sy:updateFrequency>
            <item><title>Old</title><guid>a</guid><pubDate>Mon, 03 Feb 2025 06:00:00 GMT</pubDate><enclosure url="https://x.example/a.mp3?t=1" length="1000" type="audio/mpeg"/><itunes:duration>1:02:03</itunes:duration></item>
            <item><title>New</title><pubDate>Mon, 04 Mar 2025 06:00:00 +0100</pubDate><enclosure url="https://x.example/play/2" type="audio/x-m4a"/><itunes:duration>90</itunes:duration><itunes:season>2</itunes:season><itunes:episode>5</itunes:episode><itunes:explicit>yes</itunes:explicit></item>
            <item><title>The same</title><guid>a</guid><enclosure url="https://x.example/a2.mp3"/></item>
            <item><title>A page</title><enclosure url="https://x.example/a.pdf" type="application/pdf"/></item><item><title>Text</title></item>
            <item><title>A file</title><enclosure url="file:///etc/passwd.mp3" type="audio/mpeg"/></item></channel></rss>"#,
        )
        .unwrap();
        assert_eq!((f.title.as_str(), f.about.as_str(), f.author.as_str(), f.explicit, f.every), ("The Fog Hour", "About fog.\nAnd lamps & boats.", "Ada Example", false, 360));
        assert_eq!((f.genres.join("|"), f.picture.as_str()), ("Society & Culture|Places".into(), "https://x.example/c.jpg"));
        let l: Vec<_> = f.episodes.iter().map(|e| (e.title.as_str(), e.key.as_str(), e.at, e.minutes, e.end.as_str(), e.explicit)).collect();
        // The weekday of the second is wrong, which happens.
        assert_eq!(l, [("New", "https://x.example/play/2", 1_741_064_400, 2, "m4a", true), ("Old", "a", 1_738_562_400, 63, "mp3", false)]);
        assert_eq!((f.episodes[0].season, f.episodes[0].number, f.episodes[1].size), (Some(2), Some(5), 1000));
    }

    #[test]
    fn strange_ones() {
        for bad in [&b""[..], b"<html><title>x</title></html>", b"<rss>", b"<rss><channel></channel></rss>", b"\xff\xfe\x00", b"<feed><title>x</title></feed>"] {
            assert!(read(bad).is_none());
        }
        assert_eq!(["", "x", "1:2:3:4", "99999999999999999999:1", "-5", "1:-1", "59.9"].map(minutes), [0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(["", "yesterday", "2025-02-03T06:00:00Z", "0000-00-00"].map(time), [0, 0, 1_738_562_400, 0]);
        assert_eq!(plain("5 < 6 <br/>a<script>b</script> &lt;c&gt; <"), "5 < 6\nab <c> <");
        assert_eq!(plain("a <b c<d"), "a <b c<d");
        // A long text of nothing but signs takes no longer than any other.
        let t = std::time::Instant::now();
        ["<", "<a", "&", "< a>"].iter().for_each(|x| assert_eq!(plain(&x.repeat(2_000_000)).len(), LONGEST, "{x}"));
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
        let many: String = (0..5000).map(|i| format!("<item><guid>{i}</guid><enclosure url='http://x.example/{i}.mp3'/></item>")).collect();
        assert_eq!(read(format!("<rss><channel><title>x</title>{many}").as_bytes()).unwrap().episodes.len(), 2000);
    }

    #[test]
    fn lists() {
        let l = opml(br#"<opml><head><title>x</title></head><body><outline text="All"><outline type="rss" text="Fog" xmlUrl="https://a.example/f?a=1&amp;b=2"/><outline title="Lamps" text="l" xmlUrl="http://b.example/l"/></outline>
            <outline xmlUrl="https://a.example/f?a=1&amp;b=2"/><outline text="bad" xmlUrl="file:///x"/></body></opml>"#);
        assert_eq!(l, [("https://a.example/f?a=1&b=2".to_string(), "Fog".to_string()), ("http://b.example/l".into(), "Lamps".into())]);
        assert!(opml(b"no list").is_empty());
    }
}
