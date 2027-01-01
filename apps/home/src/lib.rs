//! LectusPlay Home: keeps the LectusPlay apps of one home together. docs/home.md says how they talk to it.
//! A program of its own (main.rs), or inside the app of a computer: [`start`], and [`Running::stop`].
#![forbid(unsafe_code)]

mod away;
mod films;
mod keep;
#[path = "care/lock.rs"]
#[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
mod lock;
pub use lock::{locked, opened};
#[path = "../../core/src/login.rs"]
mod login;
mod logins;
mod page;
#[path = "../../core/src/records.rs"]
#[allow(dead_code)]
mod records;
mod rights;
pub use logins::leave_password;
pub mod service;
mod web;

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Where devices look for it.
pub const PORT: u16 = 18333;
pub const NAME: &str = "LectusPlay Home";

pub struct Options {
    pub data: PathBuf,
    /// 0 takes any free one.
    pub port: u16,
    pub name: String,
    /// The folders with films, the first is the one of `/v1/films`.
    pub films: Vec<PathBuf>,
}

/// Why it did not start.
#[derive(Debug)]
pub enum Fault {
    /// Something answers there already.
    Taken(u16),
    Port(u16, String),
    Data(PathBuf, String),
}
impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fault::Taken(p) if web::answers(*p) => write!(f, "LectusPlay Home runs on this computer already, on port {p}."),
            Fault::Taken(p) => write!(f, "Another program uses port {p} already."),
            Fault::Port(p, why) => write!(f, "Port {p} cannot be used: {why}"),
            Fault::Data(d, why) => write!(f, "The folder {} cannot be used: {why}", d.display()),
        }
    }
}

pub struct Running {
    port: u16,
    /// Another one after a copy was put back.
    now: Arc<Mutex<Arc<web::Home>>>,
    /// The first one, for tests.
    #[cfg(test)]
    home: Arc<web::Home>,
    over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Runs in threads of its own until it is stopped.
pub fn start(o: Options) -> Result<Running, Fault> {
    let l = web::listen(o.port)?;
    let port = l.local_addr().map_or(o.port, |a| a.port());
    let first = open(&o, port).map_err(|e| Fault::Data(o.data.clone(), e.to_string()))?;
    let home = Arc::new(Mutex::new(first.clone()));
    let over = Arc::new(AtomicBool::new(false));
    let (now, stop) = (home.clone(), over.clone());
    let run = move || {
        while !stop.load(Ordering::SeqCst) {
            let h = held(&now).clone();
            match l.try_clone() {
                Ok(l) => web::serve(l, h.clone(), &stop),
                Err(e) => return eprintln!("Port {port} cannot be used any more: {e}"),
            }
            // A copy was put back: everything ends and begins again with it. Whoever asks meanwhile waits for a moment.
            if h.again() && !stop.load(Ordering::SeqCst) {
                h.keep.end();
                h.end();
                drop(h);
                while !stop.load(Ordering::SeqCst) {
                    match open(&o, port) {
                        Ok(new) => {
                            *held(&now) = new;
                            break;
                        }
                        Err(e) => eprintln!("The folder {} cannot be used: {e}", o.data.display()),
                    }
                    std::thread::sleep(std::time::Duration::from_secs(2));
                }
            }
        }
    };
    let thread = std::thread::Builder::new().name("home".into()).spawn(run).map_err(|e| Fault::Port(port, e.to_string()))?;
    #[cfg(not(test))]
    drop(first);
    Ok(Running {
        port,
        now: home,
        #[cfg(test)]
        home: first,
        over,
        thread: Some(thread),
    })
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
/// Everything of it but the port.
fn open(o: &Options, port: u16) -> std::io::Result<Arc<web::Home>> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    web::care::before(&o.data, &o.name)?;
    let keep = keep::Keep::open(&o.data, &o.name)?;
    let home = Arc::new(web::Home::new(keep, o.films.first().cloned().map(films::Films::new), &o.data));
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        web::open_library(&home, &o.data, o.films.clone(), port);
        web::care::begin(&home, port);
        web::rooms::open(&home);
        web::screens::open(&home);
    }
    away::begin(&home, port);
    Ok(home)
}

impl Running {
    fn now(&self) -> Arc<web::Home> {
        held(&self.now).clone()
    }
    pub fn port(&self) -> u16 {
        self.port
    }
    pub fn devices(&self) -> usize {
        self.now().keep.devices().len()
    }
    /// Where other devices find it, such as "192.168.1.20:18333"; none without a network.
    pub fn address(&self) -> Option<String> {
        web::own_address(None, self.port).map(|a| a.to_string())
    }
    /// Lets the next device join, for the app it runs in; none is needed while nobody has joined.
    pub fn key(&self) -> Option<String> {
        (!self.now().keep.is_new()).then(|| self.now().keep.code().1)
    }
    /// For a program that does nothing else.
    pub fn wait(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
    /// Comes back when nothing is written any more, and the port is free.
    pub fn stop(self) {}
}
impl Drop for Running {
    fn drop(&mut self) {
        let Some(t) = self.thread.take() else { return };
        self.over.store(true, Ordering::SeqCst);
        let home = self.now();
        home.keep.end();
        home.end();
        drop(home);
        web::knock(self.port);
        let _ = t.join();
        // It may have been starting anew just then.
        let last = self.now();
        last.keep.end();
        last.end();
    }
}

/// The folder for the data of a person's own computer; the container says its own.
pub fn data_folder() -> PathBuf {
    let of = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = || of("HOME").unwrap_or_else(|| ".".into());
    if cfg!(windows) {
        of("LOCALAPPDATA").unwrap_or_else(|| ".".into()).join(NAME)
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support").join(NAME)
    } else {
        of("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")).join("lectusplay-home")
    }
}

/// Whether one answers on this computer.
pub fn answers(port: u16) -> bool {
    web::answers(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its only device left, but the account is still there: the device it runs on comes in again.
    #[test]
    fn its_own_device_comes_back() {
        let d = std::env::temp_dir().join(format!("lp-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = start(Options { data: d.clone(), port: 0, name: "x".into(), films: vec![] }).unwrap();
        let (k, id) = (&a.home.keep, "0123456789abcdef");
        k.set_up(&logins::tests::made("Noor", "correct horse"), id, "Phone", "phone").unwrap();
        assert_eq!(k.let_go(id), Ok(true));
        assert!(a.devices() == 0 && k.join("", "", id, "Phone", "phone").is_err());
        assert!(k.join("", &a.key().unwrap(), id, "Phone", "phone").is_ok());
        drop(a);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn starts_and_stops() {
        let d = std::env::temp_dir().join(format!("lp-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let on = |port| start(Options { data: d.clone(), port, name: "x".into(), films: vec![] });
        let a = on(0).unwrap();
        let port = a.port();
        assert!(answers(port) && a.devices() == 0 && a.key().is_none());
        let Err(e) = on(port) else { panic!() };
        assert!(matches!(e, Fault::Taken(_)) && e.to_string().contains("runs on this computer already"), "{e}");
        let t = a.home.keep.join("", "", "0123456789abcdef", "Mac", "computer").unwrap();
        // Somebody waits for news while it stops: that does not hold it up, and they are not told that they were removed.
        let w = std::thread::spawn(move || web::tests::ask(port, &format!("GET /v1/wait?since=0 HTTP/1.1\r\nAuthorization: Bearer {t}\r\n\r\n")));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let at = std::time::Instant::now();
        a.stop();
        assert!(at.elapsed().as_secs() < 3 && !answers(port));
        assert_eq!(w.join().unwrap(), (0, String::new()));
        // The same port and folder again.
        let b = on(port).unwrap();
        assert!(answers(port) && b.devices() == 1);
        assert!(b.home.keep.join("", &b.key().unwrap(), "0123456789abcdee", "Mac", "computer").is_ok());
        drop(b);
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let Err(e) = on(l.local_addr().unwrap().port()) else { panic!() };
        assert!(e.to_string().starts_with("Another program"), "{e}");
        std::fs::remove_dir_all(&d).unwrap();
        std::fs::write(&d, "").unwrap();
        assert!(matches!(on(0), Err(Fault::Data(..))));
        std::fs::remove_file(&d).unwrap();
    }
}
