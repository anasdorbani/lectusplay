//! What follows a new shelf, but not each time: while the folders are looked through for the first time it changes all the time.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Often {
    /// Somebody waits already to do it.
    waits: AtomicBool,
    last: Mutex<Option<Instant>>,
}
impl Often {
    /// Does it on a thread of its own, at most once a minute; a second one that waits is the same. `there` says whether it is still wanted.
    pub fn soon(self: &Arc<Self>, name: &str, there: impl Fn() -> bool + Send + 'static, run: impl FnOnce() + Send + 'static) {
        if self.waits.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        let last = || me.last.lock().unwrap_or_else(|e| e.into_inner());
        let end = Instant::now() + last().map_or(Duration::ZERO, |l| PAUSE.saturating_sub(l.elapsed()));
        let work = {
            let me = me.clone();
            move || {
                // A Home that is over is not held up by it.
                while Instant::now() < end && there() {
                    std::thread::sleep(Duration::from_millis(500));
                }
                *me.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
                // From here on a change is another one.
                me.waits.store(false, Ordering::SeqCst);
                if there() {
                    run();
                }
            }
        };
        if std::thread::Builder::new().name(name.into()).spawn(work).is_err() {
            self.waits.store(false, Ordering::SeqCst);
        }
    }
}
