//! One question to a plug-in: signed, with an end after five seconds whatever it does, and an answer that is not too long.

use super::Plugin;
use crate::keep::{hex, now};
use crate::login::Mac;
use crate::web::care::hooks::nowhere;
use lectusplay_lists::core::{Cancel, fetch, place_of};
use serde_json::Value;
use std::net::ToSocketAddrs;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

pub const PATIENCE: Duration = Duration::from_secs(5);
pub const LARGEST: u64 = 256 << 10;

/// HMAC-SHA256 over the time, the method, the path with what is behind the "?", and the body, so that nothing of it can be used for another question.
pub fn signature(secret: &str, t: i64, method: &str, path: &str, body: &str) -> String {
    let sum = Mac::new(secret.as_bytes()).of(&[format!("{t}.{method}.{path}.").as_bytes(), body.as_bytes()]);
    format!("t={t},v1={}", hex(&sum))
}

/// Null for an empty answer. The reason is for people, and has nothing of the address in it.
pub fn ask(p: &Plugin, method: &str, path: &str, body: &str, home: &Cancel) -> Result<Value, String> {
    let (tell, heard) = channel();
    let stop = Cancel::new();
    let sign = signature(&p.secret, now() / 1000, method, path, body);
    let (url, method, body, s) = (format!("{}{path}", p.url), method.to_string(), body.to_string(), stop.clone());
    let went = std::thread::Builder::new().name("plugin".into()).spawn(move || {
        // A name can lead to where the address itself may not.
        let bad = place_of(&url).is_some_and(|(h, port)| (h.trim_matches(['[', ']']), port).to_socket_addrs().is_ok_and(|mut l| l.any(|a| nowhere(a.ip()))));
        let r = if bad {
            Err("Nothing can be sent there.".to_string())
        } else {
            let heads = [("Content-Type", "application/json"), ("Accept", "application/json"), ("X-LectusPlay-Signature", sign.as_str())];
            fetch(&url, "LectusPlay-Home", &method, &heads, &body, PATIENCE.as_secs(), LARGEST + 1, &s).map_err(|p| p.to_string())
        };
        let _ = tell.send(r);
    });
    if went.is_err() {
        return Err("Home has too much to do.".into());
    }
    let end = Instant::now() + PATIENCE;
    let (code, b) = loop {
        match heard.recv_timeout(Duration::from_millis(50)) {
            Ok(r) => break r?,
            Err(RecvTimeoutError::Timeout) if Instant::now() < end && !home.is_cancelled() => {}
            Err(_) => {
                stop.cancel();
                return Err("It took longer than 5 seconds.".into());
            }
        }
    };
    match code {
        200..300 if b.len() as u64 > LARGEST => Err("Its answer is too long.".into()),
        200..300 if b.trim_ascii().is_empty() => Ok(Value::Null),
        200..300 => serde_json::from_slice(&b).map_err(|_| "Its answer cannot be read.".into()),
        300..400 => Err("It wants to lead to another address. Add that one, if it is right.".into()),
        n => Err(format!("It answered with error {n}.")),
    }
}
