//! The page behind a link for a guest. The key of the link is behind the #: it stays in the browser, which gives it to Home itself.

use crate::page::filled;
use std::sync::LazyLock;

static PAGE: LazyLock<String> = LazyLock::new(|| filled(include_str!("../page/guest.html")).replace("{script}", include_str!("../page/guest.js").trim()));

/// Only this script and hls.js of the web app run, and nothing goes anywhere but to Home.
pub fn policy(nonce: &str) -> String {
    format!(
        "Content-Security-Policy: default-src 'none'; script-src 'nonce-{nonce}' 'self'; style-src 'unsafe-inline'; font-src data:; img-src 'self' blob:; media-src 'self' blob:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\nReferrer-Policy: no-referrer\r\n"
    )
}
pub fn guest(nonce: &str) -> String {
    PAGE.replace("{nonce}", nonce)
}

#[cfg(test)]
mod tests {
    #[test]
    fn everything_has_its_place() {
        let p = super::guest("abc");
        assert!(p.contains("<script nonce=\"abc\">") && ["{500}", "{600}", "{700}", "{script}", "{nonce}"].iter().all(|x| !p.contains(x)) && p.len() < 100_000, "{}", p.len());
    }
}
