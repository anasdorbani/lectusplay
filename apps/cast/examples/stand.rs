//! The stand-in TV and Chromecast of the tests as a program, for tests that are not written in Rust.
//! It says where they answer, and then for each line it is given what was done to them. It ends with its input.
//!
//! cargo run --example stand -- [how long a film is, in ms]
#[path = "../tests/stand/mod.rs"]
mod stand;

use serde_json::json;
use stand::*;
use std::sync::atomic::Ordering::SeqCst;

fn main() {
    LONG.store(std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(60_000), SeqCst);
    let (tv, stick) = (Tv::new(Manners::default()), Stick::new());
    println!("{}", json!({"ssdp": tv.udp, "mdns": stick.mdns}));
    for _ in std::io::stdin().lines() {
        let t = tv.tape.lock().unwrap().as_ref().map(|t| json!({"url": t.url, "at": t.at(), "plays": t.since.is_some() && !t.off, "off": t.off}));
        let k = json!({"url": stick.last("LOAD")["media"]["contentId"], "pauses": stick.count("PAUSE"), "stops": stick.count("STOP"), "seek": stick.last("SEEK")["currentTime"]});
        println!("{}", json!({"tv": t, "volume": tv.volume.load(SeqCst), "stick": k}));
    }
}
