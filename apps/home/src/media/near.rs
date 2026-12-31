//! Being found by apps made for Jellyfin, and the line they keep open. Only while the admin wants such apps.

use super::{Ask, Home, small};
use crate::web::watch::line;
use serde_json::json;
use std::io::{self, BufReader, Write};
use std::net::{TcpStream, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

const PORT: u16 = 7359;
const LINES: usize = 64;

/// Answers "Who is JellyfinServer?" on the home network. The port is only held while it is wanted.
pub fn found(home: &Arc<Home>, port: u16) {
    let h = Arc::downgrade(home);
    let at = std::env::var("HOME_FOUND_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
    let _ = std::thread::Builder::new().name("found".into()).stack_size(256 << 10).spawn(move || answers(&h, at, port));
}
fn answers(home: &Weak<Home>, at: u16, port: u16) {
    let mut s: Option<UdpSocket> = None;
    let mut b = [0; 256];
    loop {
        let wanted = {
            let Some(h) = home.upgrade().filter(|h| !h.keep.all().over) else { return };
            h.library.get().is_some_and(|l| l.others())
        };
        if !wanted {
            s = None;
        } else if s.is_none() {
            // Another server on this computer may have it.
            s = UdpSocket::bind(("0.0.0.0", at)).and_then(|s| s.set_read_timeout(Some(Duration::from_secs(1))).map(|()| s)).ok();
        }
        let Some(u) = &s else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        let Ok((n, from)) = u.recv_from(&mut b) else { continue };
        let asked = String::from_utf8_lossy(&b[..n]).to_ascii_lowercase();
        if !crate::web::near(from.ip()) || !asked.contains("who is jellyfinserver") {
            continue;
        }
        // The address of this computer as the one that asks sees it.
        let own = UdpSocket::bind(("0.0.0.0", 0)).and_then(|s| s.connect(from).and_then(|()| s.local_addr()));
        if let (Ok(own), Some(h)) = (own, home.upgrade()) {
            let j = json!({"Address": format!("http://{}:{port}/media", own.ip()), "Id": super::server(&h), "Name": h.keep.name, "EndpointAddress": null});
            let _ = u.send_to(j.to_string().as_bytes(), from);
        }
    }
}

/// `/socket`: an app hears that it is still connected, no more. It ends when its token does.
pub fn socket(s: &mut TcpStream, home: &Home, a: &Ask, there: &dyn Fn() -> bool) -> io::Result<()> {
    static OPEN: AtomicUsize = AtomicUsize::new(0);
    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            OPEN.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let many = OPEN.fetch_add(1, Ordering::SeqCst) >= LINES;
    let _open = Open;
    if many {
        return crate::web::say(s, 429, super::JSON, "", &crate::web::why("many"), true);
    }
    s.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", line::accept(&a.key)).as_bytes())?;
    // It says something every half of this time, as told here.
    line::write(s, 1, json!({"MessageType": "ForceKeepAlive", "Data": 60, "MessageId": crate::keep::hex(&crate::keep::random::<16>())}).to_string().as_bytes())?;
    s.set_read_timeout(Some(Duration::from_secs(90)))?;
    s.set_write_timeout(Some(Duration::from_secs(20)))?;
    let mut from = BufReader::new(s.try_clone()?);
    while let Ok(f) = line::read(&mut from) {
        if home.keep.all().over || !there() {
            break;
        }
        match f {
            line::Frame::Ping(b) => line::write(s, 10, &b)?,
            line::Frame::Text(t) => {
                if let Some(j) = small::heard(&t) {
                    line::write(s, 1, j.as_bytes())?;
                }
            }
            line::Frame::End => break,
            line::Frame::Other => {}
        }
    }
    let _ = line::write(s, 8, &[]);
    Ok(())
}
