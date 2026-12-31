//! The files of the web app, packed into the program by apps/pack/web.sh. A program that was built without them has no web app, only the page to get the apps.

use super::super::word;
use std::io::{self, Write};
use std::net::TcpStream;
use std::sync::LazyLock;

pub struct File {
    name: &'static str,
    packed: bool,
    mark: &'static str,
    bytes: &'static [u8],
}

#[cfg(web_pack)]
static PACK: &[u8] = include_bytes!(env!("WEB_PACK"));
#[cfg(not(web_pack))]
static PACK: &[u8] = &[];

/// A line for each (`name gzip mark length`), an empty one, and then all of them one after the other.
static FILES: LazyLock<Vec<File>> = LazyLock::new(|| read(PACK).unwrap_or_default());
fn read(all: &'static [u8]) -> Option<Vec<File>> {
    let end = all.windows(2).position(|w| w == b"\n\n")?;
    let mut rest = &all[end + 2..];
    let mut l = vec![];
    for line in std::str::from_utf8(&all[..end]).ok()?.lines() {
        let mut p = line.split(' ');
        let (name, packed, mark, n) = (p.next()?, p.next()? == "1", p.next()?, p.next()?.parse().ok()?);
        let (bytes, after) = rest.split_at_checked(n)?;
        l.push(File { name, packed, mark, bytes });
        rest = after;
    }
    Some(l)
}

pub fn find(name: &str) -> Option<&'static File> {
    FILES.iter().find(|f| f.name == name)
}

fn sort(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "wasm" => "application/wasm",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        "css" => "text/css; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// The page of the app as it is under an address with a path: everything beside it is found from there. A page that was packed stays as it is.
pub fn under(f: &'static File, path: &str) -> std::borrow::Cow<'static, [u8]> {
    match std::str::from_utf8(f.bytes) {
        Ok(t) if f.name == "index.html" && !path.is_empty() => t.replacen("<base href=\"/\">", &format!("<base href=\"{path}/\">"), 1).into_bytes().into(),
        _ => f.bytes.into(),
    }
}

/// `had` is the mark of the one the browser has: when that is still the same, it gets nothing more. So a new version of Home is there at once.
pub fn give(s: &mut TcpStream, f: &'static File, had: &str, more: &str, path: &str, with: bool) -> io::Result<()> {
    let bytes = under(f, path);
    let mark = format!("\"{}\"", f.mark);
    let same = had.split(',').any(|h| h.trim().trim_start_matches("W/") == mark);
    let (code, n) = if same { (304, 0) } else { (200, bytes.len()) };
    let packed = if f.packed { "Content-Encoding: gzip\r\n" } else { "" };
    let head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: {}\r\nContent-Length: {n}\r\n{packed}Vary: Accept-Encoding\r\nETag: {mark}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n{more}\r\n",
        word(code),
        sort(f.name)
    );
    s.write_all(head.as_bytes())?;
    if with && !same { s.write_all(&bytes) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack() {
        let l = read(b"index.html 0 aa 5\na/b.js 1 bb 3\n\nhelloxyz").unwrap();
        assert_eq!((l.len(), l[0].bytes, l[1].bytes, l[1].packed, l[1].name), (2, &b"hello"[..], &b"xyz"[..], true, "a/b.js"));
        let page = Box::leak(Box::new(File { name: "index.html", packed: false, mark: "aa", bytes: b"<base href=\"/\"><img src=\"icon.svg\">" }));
        assert_eq!((&*under(page, ""), &*under(page, "/lectusplay")), (page.bytes, &b"<base href=\"/lectusplay/\"><img src=\"icon.svg\">"[..]));
        assert!(read(b"").is_none() && read(b"a 0 aa 9\n\nshort").is_none());
    }
}
