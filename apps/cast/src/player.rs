//! One screen that somebody uses now: a thread keeps in touch with it, and goes back to it when the connection breaks.

use crate::plays::Plays;
use crate::screen::*;
use crate::{airplay, chromecast, dlna};
use std::sync::mpsc::{self, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What every kind of screen can do. All calls come from one thread.
pub(crate) trait Far: Send {
    fn plays(&self) -> Plays;
    fn play(&mut self, p: Play) -> Result<(), Problem>;
    /// What plays there already is this.
    fn take_up(&mut self, p: Play) -> Result<(), Problem>;
    fn tell(&mut self, o: Order) -> Result<(), Problem>;
    /// What it does now. It may wait a moment for news, but not longer than a tenth of a second when there are none.
    fn look(&mut self) -> Result<Now, Problem>;
}

fn far(s: &Screen) -> Result<Box<dyn Far>, Problem> {
    if s.apple {
        return Err(Problem::Apple);
    }
    if !at_home(s.at.ip()) {
        return Err(Problem::Away);
    }
    Ok(match s.way {
        Way::Chromecast => Box::new(chromecast::Chromecast::open(s)?),
        Way::Dlna => Box::new(dlna::Dlna::open(s)?),
        Way::Airplay => Box::new(airplay::Airplay::open(s)?),
    })
}

enum Do {
    Play(Play),
    TakeUp(Play),
    Tell(Order),
}
type Asked = (Do, SyncSender<Result<(), Problem>>);

#[derive(Default)]
struct Shared {
    now: Mutex<(u64, Now)>,
    news: Condvar,
}
impl Shared {
    fn held(&self) -> MutexGuard<'_, (u64, Now)> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn set(&self, n: Now) {
        let mut s = self.held();
        let news = !s.1.same(&n);
        s.1 = n;
        if news {
            s.0 += 1;
            self.news.notify_all();
        }
    }
}

/// The remote of one screen. Dropping it leaves the screen as it is: what plays goes on.
pub struct Player {
    screen: Screen,
    plays: Plays,
    shared: Arc<Shared>,
    line: Option<Sender<Asked>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Player {
    /// Goes to a screen. Nothing changes there.
    pub fn open(s: &Screen) -> Result<Player, Problem> {
        let mut f = far(s)?;
        let shared = Arc::new(Shared::default());
        shared.set(f.look()?);
        let plays = f.plays();
        let (line, rx) = mpsc::channel::<Asked>();
        let (screen, to) = (s.clone(), shared.clone());
        let thread = std::thread::Builder::new().name("screen".into()).spawn(move || keep(f, screen, rx, to))?;
        Ok(Player { screen: s.clone(), plays, shared, line: Some(line), thread: Some(thread) })
    }
    pub fn screen(&self) -> &Screen {
        &self.screen
    }
    pub fn plays(&self) -> &Plays {
        &self.plays
    }

    fn ask(&self, d: Do) -> Result<(), Problem> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.line.as_ref().ok_or(Problem::Away)?.send((d, tx)).map_err(|_| Problem::Away)?;
        rx.recv().unwrap_or(Err(Problem::Away))
    }
    /// Plays this, whatever was there. Waits until the screen has it or refuses it.
    pub fn play(&self, p: Play) -> Result<(), Problem> {
        if p.items.get(p.first).is_none() {
            return Err(Problem::Unplayable);
        }
        self.ask(Do::Play(p))
    }
    /// The same after the app was closed: this is what it was given, and it is still on it. [`Now::state`] says `Other` when that is not so any more.
    pub fn take_up(&self, p: Play) -> Result<(), Problem> {
        self.ask(Do::TakeUp(p))
    }
    pub fn tell(&self, o: Order) -> Result<(), Problem> {
        self.ask(Do::Tell(o))
    }
    pub fn now(&self) -> Now {
        self.shared.held().1.clone().moved_on()
    }
    /// Waits until something is different from number `since`, 0 at first; gives the next number. The time that goes by is nothing different.
    pub fn wait(&self, since: u64, long: Duration) -> (u64, Now) {
        let s = self.shared.held();
        let (s, _) = self.shared.news.wait_timeout_while(s, long, |s| s.0 == since).unwrap_or_else(|e| e.into_inner());
        (s.0, s.1.clone().moved_on())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.line = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn keep(f: Box<dyn Far>, screen: Screen, rx: mpsc::Receiver<Asked>, shared: Arc<Shared>) {
    let mut far_away = Some(f);
    // What it plays, to find itself again after a break.
    let mut given: Option<Play> = None;
    let (mut next, mut pause) = (Instant::now(), 1);
    loop {
        // A screen waits for news itself, so here nothing is waited for as long as there is one.
        let wait = if far_away.is_some() { Duration::from_millis(5) } else { Duration::from_millis(200) };
        let asked = match rx.recv_timeout(wait) {
            Ok(a) => Some(a),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if far_away.is_none() && (asked.is_some() || Instant::now() >= next) {
            far_away = far(&screen).ok();
            if let (Some(f), Some(p)) = (&mut far_away, &given)
                && f.take_up(p.clone()).is_err()
            {
                far_away = None;
            }
            next = Instant::now() + Duration::from_secs(pause);
            pause = if far_away.is_some() { 1 } else { (pause * 2).min(30) };
        }
        let mut broken = false;
        if let Some((d, back)) = asked {
            let r = match &mut far_away {
                None => Err(Problem::Away),
                Some(f) => match d {
                    Do::Play(p) => {
                        given = Some(p.clone());
                        f.play(p)
                    }
                    Do::TakeUp(p) => {
                        given = Some(p.clone());
                        f.take_up(p)
                    }
                    Do::Tell(o) => f.tell(o),
                },
            };
            broken = r == Err(Problem::Away);
            // The state first, so that whoever asked sees what came of it.
            if let Some(Ok(n)) = far_away.as_mut().filter(|_| !broken).map(|f| f.look()) {
                shared.set(n);
            }
            let _ = back.send(r);
        }
        if let Some(f) = &mut far_away {
            match f.look() {
                Ok(n) => shared.set(n),
                Err(_) => broken = true,
            }
        }
        if broken {
            far_away = None;
            next = Instant::now() + Duration::from_secs(1);
        }
        if far_away.is_none() {
            let n = shared.held().1.clone();
            shared.set(Now { away: true, ..n });
        }
    }
}
