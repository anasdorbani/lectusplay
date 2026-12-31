//! The app for the TVs of LG and Samsung (apps/screens/web), at `/tv/`. Home gives it itself, so such a TV needs nothing but its browser, and what is installed there is only a frame around it.

use super::{Ask, say, why};
use std::io::{self, Write};
use std::net::TcpStream;
use std::sync::LazyLock;

/// Nothing here forbids a frame, because no rule knows files, which the app of a TV is made of. The page itself looks who is around it (main.js), and in a frame it never uses what a browser kept.
const PAGE: &str = "Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; media-src 'self' blob:; connect-src 'self'; base-uri 'none'; form-action 'none'\r\nReferrer-Policy: no-referrer\r\n";
const JS: &str = "text/javascript; charset=utf-8";

macro_rules! files {
    ($($name:literal $sort:expr, $at:literal;)*) => { &[$(($name, $sort, include_bytes!($at))),*] };
}
static FILES: &[(&str, &str, &[u8])] = files![
    "index.html" "text/html; charset=utf-8", "../../screens/web/index.html";
    "style.css" "text/css; charset=utf-8", "../../screens/web/style.css";
    "icons.js" JS, "../../screens/web/icons.js";
    "base.js" JS, "../../screens/web/base.js";
    "home.js" JS, "../../screens/web/home.js";
    "tv.js" JS, "../../screens/web/tv.js";
    "ui.js" JS, "../../screens/web/ui.js";
    "join.js" JS, "../../screens/web/join.js";
    "lists.js" JS, "../../screens/web/lists.js";
    "title.js" JS, "../../screens/web/title.js";
    "depth.js" JS, "../../screens/web/depth.js";
    "search.js" JS, "../../screens/web/search.js";
    "words.js" JS, "../../screens/web/words.js";
    "quality.js" JS, "../../screens/web/quality.js";
    "player.js" JS, "../../screens/web/player.js";
    "live.js" JS, "../../screens/web/live.js";
    "channel.js" JS, "../../screens/web/channel.js";
    "music.js" JS, "../../screens/web/music.js";
    "photos.js" JS, "../../screens/web/photos.js";
    "time.js" JS, "../../screens/web/time.js";
    "main.js" JS, "../../screens/web/main.js";
    "imdb.png" "image/png", "../../screens/web/imdb.png";
    "metacritic.png" "image/png", "../../screens/web/metacritic.png";
    "tmdb.png" "image/png", "../../screens/web/tmdb.png";
    "trakt.png" "image/png", "../../screens/web/trakt.png";
    "tvmaze.png" "image/png", "../../screens/web/tvmaze.png";
    "fresh.png" "image/png", "../../screens/web/fresh.png";
    "rotten.png" "image/png", "../../screens/web/rotten.png";
    "faces.json" "application/json; charset=utf-8", "../../../design/brand/faces.json";
    "500.woff2" "font/woff2", "page/500.woff2";
    "600.woff2" "font/woff2", "page/600.woff2";
    "700.woff2" "font/woff2", "page/700.woff2";
];
static MARKS: LazyLock<Vec<String>> = LazyLock::new(|| {
    use sha2::{Digest, Sha256};
    FILES.iter().map(|f| format!("\"{}\"", crate::keep::hex(&Sha256::digest(f.2)[..8]))).collect()
});

/// The TVs that this app is for, from what their browser says about itself.
fn meant(agent: &str) -> bool {
    agent.contains("Web0S") || agent.contains("Tizen") && agent.contains("TV")
}

/// None when the call is for somebody else.
pub(super) fn talk(s: &mut TcpStream, a: &Ask) -> Option<io::Result<()>> {
    let with = a.method != "HEAD";
    if !matches!(a.method.as_str(), "GET" | "HEAD") {
        return None;
    }
    if a.path == "/tv" || a.path == "/" && meant(&a.agent) {
        return Some(say(s, 302, "text/plain", &format!("Location: {}/tv/\r\n", a.under()), "", with));
    }
    let name = match a.path.strip_prefix("/tv/")? {
        "" => "index.html",
        n => n,
    };
    let Some(n) = FILES.iter().position(|f| f.0 == name) else { return Some(say(s, 404, "application/json", "", &why("file"), with)) };
    Some(give(s, a, n, with))
}

/// Asked for again each time, so that a new version of Home is there at once; what the TV has already is not sent again.
fn give(s: &mut TcpStream, a: &Ask, n: usize, with: bool) -> io::Result<()> {
    let ((name, sort, bytes), mark) = (FILES[n], &MARKS[n]);
    let same = a.had.split(',').any(|h| h.trim().trim_start_matches("W/") == mark);
    let (code, long) = if same { ("304 Not Modified", 0) } else { ("200 OK", bytes.len()) };
    let more = if name == "index.html" { PAGE } else { "" };
    let head =
        format!("HTTP/1.1 {code}\r\nContent-Type: {sort}\r\nContent-Length: {long}\r\nETag: {mark}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n{more}\r\n");
    s.write_all(head.as_bytes())?;
    if with && !same { s.write_all(bytes) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_the_page_names_is_there() {
        let text = |n: &str| std::str::from_utf8(FILES.iter().find(|f| f.0 == n).unwrap().2).unwrap();
        let named = |t: &str, before: &str, end: char| t.split(before).skip(1).map(|r| r.split(end).next().unwrap().to_string()).collect::<Vec<_>>();
        let (page, style) = (text("index.html"), text("style.css"));
        let l = [named(page, "src=\"", '"'), named(page, "href=\"", '"'), named(style, "url(", ')')].concat();
        let logos: Vec<_> = FILES.iter().filter_map(|f| f.0.strip_suffix(".png")).collect();
        assert!(logos.iter().all(|n| text("depth.js").contains(&format!("'{n}'"))), "{logos:?}");
        assert_eq!(l.len() + logos.len(), FILES.len() - 2, "all but the page itself and the faces");
        assert!(l.iter().all(|n| FILES.iter().any(|f| f.0 == n)), "{l:?}");
        assert!(MARKS.iter().all(|m| m.len() == 18));
    }

    #[test]
    fn which_tvs() {
        assert!(meant("Mozilla/5.0 (Web0S; Linux/SmartTV) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/79.0.3945.79 Safari/537.36 WebAppManager"));
        assert!(meant("Mozilla/5.0 (SMART-TV; LINUX; Tizen 6.0) AppleWebKit/537.36 (KHTML, like Gecko) 76.0.3809.146/6.0 TV Safari/537.36"));
        for other in [
            "",
            "Mozilla/5.0 (Linux; Tizen 2.3; SAMSUNG SM-Z130H) Mobile Safari/537.3",
            "Mozilla/5.0 (Linux; Android 9; AFTMM) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/132.0",
        ] {
            assert!(!meant(other), "{other}");
        }
    }
}
