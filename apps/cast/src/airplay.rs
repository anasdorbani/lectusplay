//! AirPlay as its first version was, which others wrote down (openairplay.github.io/airplay-spec): short questions over one connection. Only for a screen that asks for neither a pairing nor a password; see the top of this crate.

use crate::http::Line;
use crate::player::Far;
use crate::plays::{self, Plays};
use crate::screen::*;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

pub const SERVICE: &str = "_airplay._tcp.local";

pub fn screen(at: SocketAddr, called: &str, of: &dyn Fn(&str) -> String) -> Screen {
    let hex = |s: &str| u64::from_str_radix(s.trim().trim_start_matches("0x"), 16).unwrap_or(0);
    // "0x5A7FFFF7,0x1E": the lower half first.
    let f = of("features");
    let mut f = f.split(',').map(hex);
    let features = f.next().unwrap_or(0) | f.next().unwrap_or(0) << 32;
    let picture = features & 1 == 1;
    // A code or a password on the screen, or one of the pairings: Apple's old one, HomeKit's and those after it.
    let locked = hex(&of("flags")) & (1 << 3 | 1 << 7 | 1 << 9) != 0 || of("pw") == "true" || of("pw") == "1" || [27, 43, 46, 48, 51].iter().any(|b| features >> b & 1 == 1);
    let id = Some(of("deviceid")).filter(|d| !d.is_empty()).unwrap_or_else(|| called.into());
    Screen { id, way: Way::Airplay, name: called.into(), maker: String::new(), model: of("model"), at, page: String::new(), sound_only: !picture, apple: locked || !picture }
}

pub struct Airplay {
    line: Line,
    given: Play,
    at: usize,
    began: bool,
    looked: Option<Instant>,
    now: Now,
}

/// `<key>rate</key><real>1</real>` in what it says of itself.
fn real(x: &str, key: &str) -> Option<f64> {
    let r = &x[x.find(&format!("<key>{key}</key>"))? + key.len() + 11..];
    let r = &r[r.find('>')? + 1..];
    r[..r.find('<')?].trim().parse().ok().filter(|n: &f64| n.is_finite())
}

impl Airplay {
    pub fn open(s: &Screen) -> Result<Airplay, Problem> {
        let mut a = Airplay { line: Line::new(s.at, true), given: Play::default(), at: 0, began: false, looked: None, now: Now::default() };
        a.ask("GET", "/server-info", "")?;
        Ok(a)
    }
    fn ask(&mut self, method: &str, path: &str, body: &str) -> Result<String, Problem> {
        let a = self.line.ask(method, path, &[("Content-Type", "text/parameters"), ("X-Apple-Session-ID", "1bd6ceeb-fffd-456c-a09c-996053a7a08c")], body.as_bytes())?;
        match a.code {
            200 => Ok(a.text()),
            401 | 403 | 470 => Err(Problem::Apple),
            404 | 405 | 501 => Err(Problem::Cannot),
            c => Err(Problem::Strange(format!("Error {c}"))),
        }
    }
    fn load(&mut self, n: usize, from: u64) -> Result<(), Problem> {
        let i = self.given.items.get(n).ok_or(Problem::Unplayable)?.clone();
        if i.url.contains(['\r', '\n']) {
            return Err(Problem::Unplayable);
        }
        (self.at, self.began, self.looked) = (n, false, None);
        // It takes the place only as a part of the whole.
        let part = if i.ms > 0 { from as f64 / i.ms as f64 } else { 0. };
        self.now = Now { state: State::Loading, item: i.id, title: i.title, url: i.url.clone(), ms: from, length: i.ms, ..Now::default() };
        self.ask("POST", "/play", &format!("Content-Location: {}\nStart-Position: {part:.6}\n", i.url)).map(|_| ()).inspect_err(|_| self.now.state = State::Failed)
    }
}

impl Far for Airplay {
    fn plays(&self) -> Plays {
        plays::airplay()
    }
    fn play(&mut self, p: Play) -> Result<(), Problem> {
        let (n, from) = (p.first, p.from);
        self.given = p;
        self.load(n, from)
    }
    /// It never says what it plays, so it is believed.
    fn take_up(&mut self, p: Play) -> Result<(), Problem> {
        if let Some(i) = p.items.get(p.first) {
            self.now = Now { state: State::Loading, item: i.id.clone(), title: i.title.clone(), url: i.url.clone(), length: i.ms, ..Now::default() };
        }
        (self.at, self.given, self.began, self.looked) = (p.first, p, true, None);
        Ok(())
    }
    fn tell(&mut self, o: Order) -> Result<(), Problem> {
        self.looked = None;
        let path = match o {
            Order::Pause => "/rate?value=0.000000".into(),
            Order::Go => "/rate?value=1.000000".into(),
            Order::To(ms) => format!("/scrub?position={:.3}", ms as f64 / 1000.),
            Order::Stop => {
                (self.now, self.began) = (Now::default(), false);
                "/stop".into()
            }
            Order::Item(n) => return if n < self.given.items.len() { self.load(n, 0) } else { Err(Problem::Cannot) },
            Order::Volume(_) | Order::Mute(_) | Order::Words(_) => return Err(Problem::Cannot),
        };
        self.ask("POST", &path, "").map(|_| ())
    }
    fn look(&mut self) -> Result<Now, Problem> {
        if self.looked.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            std::thread::sleep(Duration::from_millis(40));
            return Ok(self.now.clone());
        }
        self.looked = Some(Instant::now());
        if matches!(self.now.state, State::Idle | State::Ended | State::Failed) {
            // Only whether it is still there.
            self.ask("GET", "/server-info", "")?;
            return Ok(self.now.clone());
        }
        let x = self.ask("GET", "/playback-info", "")?;
        self.now.at = Instant::now();
        let of = |k: &str| real(&x, k).map(|n| (n.max(0.) * 1000.) as u64);
        match (of("duration").filter(|d| *d > 0), of("position"), real(&x, "rate")) {
            (Some(d), Some(p), r) => {
                self.began = true;
                (self.now.length, self.now.ms) = (d, p);
                self.now.state = if r.unwrap_or(0.) > 0. { State::Playing } else { State::Paused };
            }
            // Nothing is there any more.
            _ if self.began => {
                self.began = false;
                let end = self.now.length == 0 || self.now.ms + 20_000 >= self.now.length;
                if end && self.at + 1 < self.given.items.len() {
                    self.load(self.at + 1, 0)?;
                } else {
                    self.now.state = if end { State::Ended } else { State::Idle };
                }
            }
            _ => {}
        }
        Ok(self.now.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_asks_for_a_pairing() {
        let s = |f: &str, flags: &str, pw: &str| {
            screen("192.168.1.7:7000".parse().unwrap(), "Study", &|k| {
                match k {
                    "features" => f,
                    "flags" => flags,
                    "pw" => pw,
                    _ => "",
                }
                .to_string()
            })
        };
        let is = |f: &str, flags: &str, pw: &str| (s(f, flags, pw).apple, s(f, flags, pw).sound_only);
        assert_eq!(is("0x39f7", "0x4", ""), (false, false), "the first ones");
        assert_eq!(is("0x5A7FFFF7,0x1E", "0x244", ""), (true, false), "of today");
        assert_eq!((is("0x39f7", "", "true"), is("0x39f7", "0x8", ""), is("0x200", "", "")), ((true, false), (true, false), (true, true)));
        assert_eq!(is("0x39f7,0x800", "", ""), (true, false));
        assert_eq!((real("<key>rate</key><real>1.5</real>", "rate"), real("<key>rate</key>", "rate"), real("", "x")), (Some(1.5), None, None));
    }
}
