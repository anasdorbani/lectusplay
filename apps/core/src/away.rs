//! One Home at several addresses (docs/home.md, "Away from home"): which of them are asked, in what order, and how it is made sure that it is the same Home before it gets the token.

use crate::home::HomeProblem;
use crate::proof::{Place, Shared};
use crate::records::{Json, map, text};
use std::net::UdpSocket;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// No more than so many are kept and asked.
const MOST: usize = 12;
/// So long after the one before it the next one is asked as well: nobody waits for one that is dead.
const NEXT: Duration = Duration::from_millis(250);
/// So long a better one may still answer after another one did, when this device has just come into another network.
const BETTER: Duration = Duration::from_millis(300);

/// Another way to the same Home.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeWay {
    /// "192.168.1.20:18333", or "https://films.example.org/lectusplay".
    pub at: String,
    /// "home", "tailscale" or "own"; "" for one that somebody typed.
    pub kind: String,
    /// The one that is used now.
    pub now: bool,
}

/// What Home told of its addresses, in its order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Addresses {
    pub known: Vec<(String, String)>,
    /// The mark of that list, for Home to know whether there is something new.
    pub mark: String,
}
impl Addresses {
    /// Takes what is in an answer; false when there was nothing in it, or nothing new.
    pub fn learn(&mut self, j: &Json) -> bool {
        let Some(Json::List(l)) = j.get("addresses") else { return false };
        // Kinds that do not exist yet are taken as well.
        let known = l.iter().filter_map(|x| Some((x.str("kind").to_string(), Place::read(x.str("at"))?.text()))).take(MOST).collect();
        let new = Addresses { known, mark: j.str("at").chars().filter(char::is_ascii_alphanumeric).take(32).collect() };
        let is = new != *self;
        *self = new;
        is
    }
    pub fn line(&self) -> Json {
        map([("mark", text(&self.mark)), ("known", Json::List(self.known.iter().map(|(kind, at)| map([("kind", text(kind)), ("at", text(at))])).collect()))])
    }
    pub fn read(j: &Json) -> Addresses {
        Addresses { mark: j.str("mark").into(), known: j.list("known").iter().map(|x| (x.str("kind").into(), x.str("at").into())).collect() }
    }

    /// Who is asked, and how long after the first. `used` are those this device came in by, the last good one first; a computer that is Home itself stays with itself.
    /// In another network than before (`fresh`) the best one begins together with the last good one.
    pub fn order(&self, used: &[String], fresh: bool) -> Vec<Try> {
        let mut l: Vec<String> = vec![];
        let place = |a: &str| Place::read(a).map(|p| p.text());
        let itself = |a: &String| a.starts_with("127.") || a.starts_with("localhost:") || a.starts_with("[::1]:");
        let used: Vec<String> = used.iter().filter_map(|a| place(a)).collect();
        let mut add = |a: &String| {
            if !l.contains(a) && l.len() < MOST {
                l.push(a.clone());
            }
        };
        used.iter().filter(|a| itself(a)).for_each(&mut add);
        // With an old Home that tells nothing, they are what there is.
        self.known.iter().for_each(|k| add(&k.1));
        used.iter().for_each(&mut add);
        let mut l: Vec<Try> = l.into_iter().enumerate().map(|(rank, at)| Try { at, rank, after: Duration::ZERO }).collect();
        let last = used.first().and_then(|u| l.iter().position(|t| t.at == *u));
        if let Some(n) = last {
            let t = l.remove(n);
            l.insert(0, t);
        }
        // The best and the last good one at once, when both are worth it.
        let together = fresh && l.first().is_some_and(|t| t.rank > 0);
        for (n, t) in l.iter_mut().enumerate() {
            t.after = NEXT * (n as u32).saturating_sub(together as u32);
        }
        l
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Try {
    pub at: String,
    /// 0 is the best.
    pub rank: usize,
    pub after: Duration,
}

/// Asks them one after the other without waiting for the one before, and takes the first that is good. `fresh` as in `order`: then a better one gets a moment more.
/// The answers of the others are thrown away; none of them ever got more than a question.
pub(crate) fn first<T: Send + 'static>(l: Vec<Try>, fresh: bool, one: impl Fn(&str) -> Result<T, HomeProblem> + Send + Sync + 'static) -> Result<(String, T), HomeProblem> {
    let (to, from) = mpsc::channel();
    let (one, begun) = (Arc::new(one), Instant::now());
    let (mut next, mut open) = (0, vec![]);
    let mut why = HomeProblem::Away;
    let mut good: Option<(usize, T, Instant)> = None;
    loop {
        let now = begun.elapsed();
        // When nobody is left to wait for, the next one need not wait either.
        while good.is_none() && next < l.len() && (l[next].after <= now || open.is_empty()) {
            let (to, one, at, n) = (to.clone(), one.clone(), l[next].at.clone(), next);
            if std::thread::Builder::new().name("address".into()).spawn(move || _ = to.send((n, one(&at)))).is_ok() {
                open.push(next);
            }
            next += 1;
        }
        if let Some((n, _, till)) = &good
            && (Instant::now() >= *till || !open.iter().any(|o| l[*o].rank < l[*n].rank))
        {
            return good.map(|(n, t, _)| (l[n].at.clone(), t)).ok_or(why);
        }
        if good.is_none() && open.is_empty() && next >= l.len() {
            return Err(why);
        }
        let till = good.as_ref().map(|g| g.2).or(l.get(next).map(|t| begun + t.after)).unwrap_or_else(|| Instant::now() + Duration::from_secs(1));
        if let Ok((n, r)) = from.recv_timeout(till.saturating_duration_since(Instant::now()).max(Duration::from_millis(1))) {
            open.retain(|o| *o != n);
            match r {
                Ok(t) if good.as_ref().is_none_or(|g| l[n].rank < l[g.0].rank) => {
                    let till = good.map_or_else(|| Instant::now() + if fresh { BETTER } else { Duration::ZERO }, |g| g.2);
                    good = Some((n, t, till));
                }
                Ok(_) => {}
                // Somebody else being there says more than nobody.
                Err(HomeProblem::Other) => why = HomeProblem::Other,
                Err(_) => {}
            }
        }
    }
}

/// What a network looks like from here: the addresses this device has towards the outside and in Tailscale. Nothing is sent for it. Another text means another network.
pub(crate) fn network() -> String {
    let own = |to: &str| UdpSocket::bind("0.0.0.0:0").and_then(|u| u.connect(to).and_then(|_| u.local_addr())).map(|a| a.ip().to_string()).unwrap_or_default();
    format!("{} {} {}", own("192.0.2.1:9"), own("192.168.1.1:9"), own("100.100.100.100:9"))
}

/// Whether this device is in a Tailscale network now.
pub(crate) fn has_tailscale() -> bool {
    let own = UdpSocket::bind("0.0.0.0:0").and_then(|u| u.connect("100.100.100.100:9").and_then(|_| u.local_addr()));
    own.is_ok_and(|a| matches!(a.ip(), std::net::IpAddr::V4(a) if a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64))
}

/// One question that only the Home of this token can answer.
pub(crate) struct Question {
    pub nonce: String,
    pub body: String,
    shared: Shared,
    at: String,
}
impl Question {
    pub fn new(token: &str, at: &str) -> Option<Question> {
        let mut b = [0; 16];
        getrandom::getrandom(&mut b).ok()?;
        let (nonce, shared) = (crate::login::hex(&b), Shared::of_token(token));
        let body = map([("nonce", text(&nonce)), ("at", text(at)), ("who", text(&crate::login::hex(&shared.who(&nonce, at))))]).text();
        Some(Question { nonce, body, shared, at: at.into() })
    }
    pub fn is_answer(&self, j: &Json, home: &str) -> bool {
        let said = crate::login::unhex(j.str("proof")).and_then(|b| <[u8; 32]>::try_from(b).ok());
        said.is_some_and(|b| crate::login::equal(&b, &self.shared.proof(&self.nonce, &self.at, home)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(l: &[&str]) -> Addresses {
        Addresses { known: l.iter().map(|a| ("home".to_string(), a.to_string())).collect(), mark: "m".into() }
    }
    fn ats(l: &[Try]) -> Vec<(&str, u64)> {
        l.iter().map(|t| (t.at.as_str(), t.after.as_millis() as u64)).collect()
    }
    const HOME: &str = "192.168.1.20:18333";
    const TAIL: &str = "100.101.102.103:18333";
    const OWN: &str = "https://films.example.org";

    #[test]
    fn in_what_order() {
        let a = told(&[HOME, TAIL, OWN]);
        assert_eq!(ats(&a.order(&["192.168.1.20".into()], false)), [(HOME, 0), (TAIL, 250), (OWN, 500)]);
        assert_eq!(ats(&a.order(&[OWN.into(), "192.168.1.20".into(), "nas".into()], false)), [(OWN, 0), (HOME, 250), (TAIL, 500), ("nas:18333", 750)]);
        assert_eq!(ats(&a.order(&[OWN.into()], true)), [(OWN, 0), (HOME, 0), (TAIL, 250)]);
        assert_eq!(ats(&a.order(&["127.0.0.1".into()], true))[0], ("127.0.0.1:18333", 0));
        assert_eq!(a.order(&["127.0.0.1".into()], true)[1].after, NEXT, "a computer that is Home itself needs no other");
        assert_eq!(ats(&Addresses::default().order(&["nas".into(), "192.168.1.20".into()], true)), [("nas:18333", 0), (HOME, 250)]);
        assert!(Addresses::default().order(&[], true).is_empty());
    }

    #[test]
    fn learning() {
        let mut a = Addresses::default();
        let j = |s: &str| Json::read(s).unwrap();
        assert!(!a.learn(&j("{\"rev\":1}")));
        let l = j(r#"{"addresses":[{"kind":"home","at":"192.168.1.20:18333"},{"kind":"own","at":"https://films.example.org/a/"},{"kind":"new","at":"a b"},{"at":7}],"at":"0a1b2c3d"}"#);
        assert!(a.learn(&l) && !a.learn(&l));
        assert_eq!(a.known, [("home".to_string(), HOME.to_string()), ("own".into(), "https://films.example.org/a".into())]);
        assert_eq!(Addresses::read(&a.line()), a);
    }

    /// Each answers after so many ms, or fails.
    fn run(l: Vec<Try>, fresh: bool, answers: &'static [(&'static str, u64, bool)]) -> (Result<String, HomeProblem>, u64) {
        let begun = Instant::now();
        let r = first(l, fresh, move |at| {
            let (_, ms, good) = answers.iter().find(|a| a.0 == at).unwrap();
            std::thread::sleep(Duration::from_millis(*ms));
            if *good { Ok(()) } else { Err(if *ms < 50 { HomeProblem::Other } else { HomeProblem::Away }) }
        });
        (r.map(|x| x.0), begun.elapsed().as_millis() as u64)
    }

    #[test]
    fn nobody_waits_for_a_dead_one() {
        let a = told(&[HOME, TAIL, OWN]);
        // The last good one is dead: the next one answers long before it gives up.
        let (r, ms) = run(a.order(&[HOME.into()], false), false, &[(HOME, 3000, false), (TAIL, 20, true), (OWN, 20, true)]);
        assert!(r == Ok(TAIL.into()) && (250..600).contains(&ms), "{r:?} {ms}");
        // It says at once that it is not there: the next one is asked at once.
        let (r, ms) = run(a.order(&[HOME.into()], false), false, &[(HOME, 5, false), (TAIL, 5, true), (OWN, 5, true)]);
        assert!(r == Ok(TAIL.into()) && ms < 200, "{r:?} {ms}");
        // Back at home: both answer, and the home is better although it takes longer.
        let (r, ms) = run(a.order(&[OWN.into()], true), true, &[(OWN, 10, true), (HOME, 80, true), (TAIL, 900, true)]);
        assert!(r == Ok(HOME.into()) && ms < 250, "{r:?} {ms}");
        // Still away: a moment for the home, no more.
        let (r, ms) = run(a.order(&[OWN.into()], true), true, &[(OWN, 10, true), (HOME, 3000, false), (TAIL, 3000, false)]);
        assert!(r == Ok(OWN.into()) && (300..600).contains(&ms), "{r:?} {ms}");
        // Later on, in the same network, no moment at all.
        let (r, ms) = run(a.order(&[OWN.into()], false), false, &[(OWN, 10, true), (HOME, 3000, false), (TAIL, 3000, false)]);
        assert!(r == Ok(OWN.into()) && ms < 200, "{r:?} {ms}");
        let (r, _) = run(a.order(&[HOME.into()], false), false, &[(HOME, 5, false), (TAIL, 60, false), (OWN, 60, false)]);
        assert_eq!(r, Err(HomeProblem::Other));
        assert_eq!(first::<()>(vec![], true, |_| Ok(())).map(|x| x.0), Err(HomeProblem::Away));
    }
}
