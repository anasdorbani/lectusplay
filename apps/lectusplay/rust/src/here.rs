//! "Use this computer as the home": the server of apps/home inside the app. Phones do not have it.
pub use of::*;

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod of {
    use lectusplay_home::{Fault, Options, Running, start as begin};
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard};

    static HERE: Mutex<Option<Running>> = Mutex::new(None);
    fn here() -> MutexGuard<'static, Option<Running>> {
        HERE.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn start(data: PathBuf, port: u16, name: String) -> Result<(), (&'static str, String)> {
        let mut h = here();
        if h.is_none() {
            *h = Some(begin(Options { data, port, name, films: None }).map_err(|e| (if matches!(e, Fault::Taken(_)) { "port" } else { "failed" }, e.to_string()))?);
        }
        Ok(())
    }
    pub fn stop() {
        here().take();
    }
    /// None while it is off.
    pub fn address() -> Option<String> {
        here().as_ref().map(|r| r.address().unwrap_or_default())
    }
    pub fn key() -> String {
        here().as_ref().and_then(|r| r.key()).unwrap_or_default()
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod of {
    pub fn start(_: std::path::PathBuf, _: u16, _: String) -> Result<(), (&'static str, String)> {
        Err(("failed", "Only a computer can be the home.".into()))
    }
    pub fn stop() {}
    pub fn address() -> Option<String> {
        None
    }
    pub fn key() -> String {
        String::new()
    }
}
