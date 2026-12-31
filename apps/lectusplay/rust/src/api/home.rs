//! LectusPlay Home for the app: core/src/home.rs, and where a record belongs in the catalog of this device.
use super::library::{Core, TitleOut, plain};
use crate::frb_generated::StreamSink;
use flutter_rust_bridge::frb;
use lectusplay_core as core;
use lectusplay_core::{Cancel, Filter, HomeChange, HomeProblem, Kind, Order};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Why it did not work: a code for the app, and words for people.
pub struct NoHome {
    /// "away", "other", "gone", "code", "new", "refused", "login", "many", "name", "short", "own", "port" or "failed".
    pub code: String,
    pub words: String,
}
fn no(p: HomeProblem) -> NoHome {
    let (code, words) = match p {
        HomeProblem::Away => ("away", "LectusPlay Home does not answer.".into()),
        HomeProblem::Other => ("other", "This is not your LectusPlay Home.".into()),
        HomeProblem::Gone => (
            "gone",
            "This device was removed from LectusPlay Home.".into(),
        ),
        HomeProblem::Code => ("code", "This code is wrong or too old.".into()),
        HomeProblem::New => ("new", "No device has joined yet.".into()),
        HomeProblem::Refused => ("refused", "Nobody let this device in.".into()),
        HomeProblem::Login => ("login", "The name or the password is not right.".into()),
        HomeProblem::Many(s) => (
            "many",
            format!(
                "Too many tries. Wait {}.",
                if s < 60 {
                    format!("{s} seconds")
                } else {
                    format!("{} minutes", s.div_ceil(60))
                }
            ),
        ),
        HomeProblem::Name => ("name", "Somebody else signs in with this name.".into()),
        HomeProblem::Short => ("short", "At least 6 characters.".into()),
        HomeProblem::Own => ("own", "Only the admin may change this login.".into()),
        HomeProblem::Failed(w) => ("failed", w),
    };
    NoHome {
        code: code.into(),
        words,
    }
}

#[frb]
pub struct FoundHome {
    pub address: String,
    pub id: String,
    pub name: String,
    pub new: bool,
    /// Somebody can sign in with a name and a password.
    #[frb(default = false)]
    pub logins: bool,
    /// Its address shows the whole app in a browser.
    #[frb(default = false)]
    pub web: bool,
}
fn found(f: core::HomeFound) -> FoundHome {
    FoundHome {
        address: f.address,
        id: f.id,
        name: f.name,
        new: f.new,
        logins: f.logins,
        web: f.web,
    }
}

pub struct LoginOut {
    pub who: String,
    pub name: String,
}

pub struct Looking {
    pub done: u32,
    pub all: u32,
    pub found: Option<FoundHome>,
}

pub struct HomeState {
    pub joined: bool,
    pub removed: bool,
    pub name: String,
    pub address: String,
    pub device: String,
    /// When everything was last the same here and there; 0 for never.
    pub same: i64,
    pub waiting: u32,
    pub off: Vec<String>,
}

pub struct HomeDeviceOut {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub seen: i64,
    pub this: bool,
}

pub struct HomeCodeOut {
    pub digits: String,
    /// What the QR code holds.
    pub link: String,
}

pub struct GuestOut {
    pub ask: String,
    pub name: String,
    pub kind: String,
    pub digits: String,
}
fn asks(a: core::HomeAsk) -> GuestOut {
    GuestOut {
        ask: a.ask,
        name: a.name,
        kind: a.kind,
        digits: a.digits,
    }
}

pub struct AskedOut {
    pub address: String,
    pub ask: String,
    pub secret: String,
    pub digits: String,
    /// What the QR code holds.
    pub link: String,
}

/// A device that has just joined.
pub struct CameOut {
    pub name: String,
    pub kind: String,
}

pub struct LiveOut {
    pub news: bool,
    pub asks: Vec<GuestOut>,
    pub came: Vec<CameOut>,
    /// The number of its library when it is another one now, else 0.
    pub shelf: i64,
    /// The number of its recordings when it is another one now, else 0.
    pub taped: i64,
    /// Home does not answer at the moment.
    pub away: bool,
    pub gone: bool,
}

pub struct RecordOut {
    pub key: String,
    pub time: i64,
    pub value: Option<String>,
    pub place: String,
    pub sign: String,
}
fn record(r: core::HomeRecord) -> RecordOut {
    RecordOut {
        key: r.key,
        time: r.time,
        value: r.value,
        place: r.place,
        sign: r.sign,
    }
}

pub struct ChangeIn {
    pub key: String,
    /// 0 for now.
    pub time: i64,
    pub value: Option<String>,
    pub place: String,
    pub sign: String,
    pub before: bool,
}

pub struct PlacedIn {
    pub key: String,
    pub place: String,
    pub sign: String,
}

#[frb(opaque)]
pub struct HomeLink {
    home: Arc<core::Home>,
    looking: Mutex<Cancel>,
    live: Mutex<Cancel>,
    asking: Mutex<Cancel>,
}

fn fresh(of: &Mutex<Cancel>) -> Cancel {
    let mut c = of.lock().unwrap();
    c.cancel();
    *c = Cancel::new();
    c.clone()
}

impl HomeLink {
    pub fn open(file: String) -> Result<HomeLink, String> {
        let home = core::Home::open(Path::new(&file)).map_err(|e| e.to_string())?;
        let home = Arc::new(home);
        super::sources::home_is(&home); // its films are a service of their own
        Ok(HomeLink {
            home,
            looking: Mutex::default(),
            live: Mutex::default(),
            asking: Mutex::default(),
        })
    }
    #[frb(sync)]
    pub fn state(&self) -> HomeState {
        let s = self.home.status();
        HomeState {
            joined: s.joined,
            removed: s.removed,
            name: s.name,
            address: s.address,
            device: s.device,
            same: s.same,
            waiting: s.waiting,
            off: s.off,
        }
    }

    /// Looks around in the networks of these addresses of this device. A new search ends the one before.
    pub fn find(&self, own: Vec<String>, port: u16, sink: StreamSink<Looking>) {
        let c = fresh(&self.looking);
        core::find_home(&own, port, &c, &|done, all, f| {
            // A word for every eighth address is enough to see it move.
            if (f.is_some() || done % 8 == 0 || done == all)
                && sink
                    .add(Looking {
                        done,
                        all,
                        found: f.map(found),
                    })
                    .is_err()
            {
                c.cancel();
            }
        });
    }
    #[frb(sync)]
    pub fn stop_finding(&self) {
        self.looking.lock().unwrap().cancel();
    }

    pub fn join(
        &self,
        address: String,
        code: String,
        key: String,
        name: String,
        kind: String,
    ) -> Result<(), NoHome> {
        self.home
            .join(&address, &code, &key, &name, &kind)
            .map_err(no)
    }
    /// Joins with a name and a password, and gives the person they belong to.
    /// The first account of a new Home, made before on this device, and joins. "own" when somebody was faster.
    #[allow(clippy::too_many_arguments)]
    pub fn set_up(
        &self,
        address: String,
        login: LoginKept,
        who: String,
        face: String,
        color: String,
        device: String,
        kind: String,
    ) -> Result<String, NoHome> {
        self.home
            .set_up(&address, &kept(login), &who, &face, &color, &device, &kind)
            .map_err(no)
    }
    pub fn put_login(&self, who: String, login: LoginKept) -> Result<(), NoHome> {
        self.home.put_login(&who, &kept(login)).map_err(no)
    }
    pub fn login(
        &self,
        address: String,
        name: String,
        password: String,
        device: String,
        kind: String,
    ) -> Result<String, NoHome> {
        self.home
            .login(&address, &name, &password, &device, &kind)
            .map_err(no)
    }
    pub fn logins(&self) -> Result<Vec<LoginOut>, NoHome> {
        self.home
            .logins()
            .map(|l| {
                l.into_iter()
                    .map(|(who, name)| LoginOut { who, name })
                    .collect()
            })
            .map_err(no)
    }
    pub fn set_login(&self, who: String, name: String, password: String) -> Result<(), NoHome> {
        self.home.set_login(&who, &name, &password).map_err(no)
    }
    pub fn remove_login(&self, who: String) -> Result<(), NoHome> {
        self.home.remove_login(&who).map_err(no)
    }
    pub fn also(&self, address: String) -> Result<(), NoHome> {
        self.home.also(&address).map_err(no)
    }
    pub fn leave(&self) {
        self.quiet();
        self.home.leave();
    }

    /// Asks to be let in. `let_in` then waits for the answer.
    pub fn ask_in(&self, address: String, name: String, kind: String) -> Result<AskedOut, NoHome> {
        let q = self.home.ask_in(&address, &name, &kind).map_err(no)?;
        Ok(AskedOut {
            link: format!("http://{}/a#{}", q.at, q.ask),
            address: q.address,
            ask: q.ask,
            secret: q.secret,
            digits: q.digits,
        })
    }
    pub fn let_in(&self, asked: AskedOut) -> Result<(), NoHome> {
        let c = fresh(&self.asking);
        self.home
            .let_in(
                &core::HomeAsked {
                    address: asked.address,
                    ask: asked.ask,
                    secret: asked.secret,
                    digits: asked.digits,
                    at: String::new(),
                },
                &c,
            )
            .map_err(no)
    }
    #[frb(sync)]
    pub fn stop_asking(&self) {
        self.asking.lock().unwrap().cancel();
    }

    pub fn code(&self) -> Result<HomeCodeOut, NoHome> {
        self.home
            .code()
            .map(|c| HomeCodeOut {
                link: format!("http://{}/j#{}", c.at, c.key),
                digits: c.digits,
            })
            .map_err(no)
    }
    pub fn devices(&self) -> Result<Vec<HomeDeviceOut>, NoHome> {
        let l = self.home.devices().map_err(no)?;
        Ok(l.into_iter()
            .map(|d| HomeDeviceOut {
                id: d.id,
                name: d.name,
                kind: d.kind,
                seen: d.seen,
                this: d.this,
            })
            .collect())
    }
    pub fn let_go(&self, id: String) -> Result<(), NoHome> {
        self.home.let_go(&id).map_err(no)
    }
    pub fn asked(&self, ask: String) -> Result<GuestOut, NoHome> {
        self.home.asked(&ask).map(asks).map_err(no)
    }
    pub fn answer(&self, ask: String, ok: bool) -> Result<(), NoHome> {
        self.home.answer(&ask, ok).map_err(no)
    }

    /// Any call of docs/home.md, for the pages that look after Home: the code and the answer as they came. `path` begins with "/v1/".
    pub fn plain(&self, method: String, path: String, body: String) -> Result<PlainOut, NoHome> {
        self.home
            .plain(&method, &path, &body)
            .map(|(code, body)| PlainOut { code, body })
            .map_err(no)
    }
    /// How an address of Home begins just now, for files that need no token.
    pub fn base(&self) -> Result<String, NoHome> {
        self.home.way().map(|w| w.0).map_err(no)
    }

    pub fn records(&self) -> Vec<RecordOut> {
        self.home.records().into_iter().map(record).collect()
    }
    /// Gives the records as they are afterwards.
    pub fn put(&self, all: Vec<ChangeIn>) -> Vec<RecordOut> {
        self.home
            .put(
                all.into_iter()
                    .map(|c| HomeChange {
                        key: c.key,
                        time: c.time,
                        value: c.value,
                        place: c.place,
                        sign: c.sign,
                        before: c.before,
                    })
                    .collect(),
            )
            .into_iter()
            .map(record)
            .collect()
    }
    pub fn placed(&self, all: Vec<PlacedIn>) {
        self.home
            .placed(all.into_iter().map(|p| (p.key, p.place, p.sign)).collect());
    }
    pub fn takes_part(&self, what: String, on: bool) {
        self.home.takes_part(&what, on);
    }
    /// Gives what changed elsewhere.
    pub fn sync(&self) -> Result<Vec<RecordOut>, NoHome> {
        self.home
            .sync()
            .map(|l| l.into_iter().map(record).collect())
            .map_err(no)
    }

    /// Tells what happens at home, as long as somebody listens or until `quiet`. Has a thread of its own, since it mostly waits.
    pub fn live(&self, sink: StreamSink<LiveOut>) {
        let (c, home) = (fresh(&self.live), self.home.clone());
        std::thread::spawn(move || {
            let (mut known, mut last, mut had, mut away): (Vec<String>, Option<i64>, i64, u64) =
                (vec![], None, 0, 0);
            let mut mark = 0;
            while !c.is_cancelled() {
                let said = match home.wait(&known, last, had, mark, &c) {
                    Ok(core::HomeNews {
                        news,
                        asks: l,
                        came,
                        last: to,
                        library,
                        taped,
                    }) => {
                        last = to.or(last);
                        let same =
                            l.len() == known.len() && l.iter().all(|a| known.contains(&a.ask));
                        known = l.iter().map(|a| a.ask.clone()).collect();
                        let was = std::mem::take(&mut away);
                        let shelf = if std::mem::replace(&mut had, library) == library {
                            0
                        } else {
                            library
                        };
                        let taped = if std::mem::replace(&mut mark, taped) == taped {
                            0
                        } else {
                            taped
                        };
                        if !news && same && came.is_empty() && shelf == 0 && taped == 0 && was == 0
                        {
                            continue;
                        }
                        LiveOut {
                            news: news || was > 0,
                            asks: l.into_iter().map(asks).collect(),
                            came: came
                                .into_iter()
                                .map(|c| CameOut {
                                    name: c.name,
                                    kind: c.kind,
                                })
                                .collect(),
                            shelf,
                            taped,
                            away: false,
                            gone: false,
                        }
                    }
                    Err(_) if c.is_cancelled() => return,
                    Err(HomeProblem::Gone) => {
                        let _ = sink.add(LiveOut {
                            news: false,
                            asks: vec![],
                            came: vec![],
                            shelf: 0,
                            taped: 0,
                            away: false,
                            gone: true,
                        });
                        return;
                    }
                    Err(_) => {
                        away += 1;
                        known.clear();
                        LiveOut {
                            news: false,
                            asks: vec![],
                            came: vec![],
                            shelf: 0,
                            taped: 0,
                            away: true,
                            gone: false,
                        }
                    }
                };
                let news = said.news;
                if sink.add(said).is_err() {
                    return;
                }
                if away > 0 {
                    pause(&c, (2 << away.min(5)) * 1000);
                } else if news {
                    // The sync that follows says from where to wait on.
                    pause(&c, 700);
                }
            }
        });
    }
    #[frb(sync)]
    pub fn quiet(&self) {
        self.live.lock().unwrap().cancel();
    }
}

pub struct PlainOut {
    pub code: u16,
    pub body: String,
}

/// What is kept of a name and a password; the password is not in it.
pub struct LoginKept {
    pub name: String,
    pub salt: String,
    pub rounds: u32,
    pub stored: String,
}
fn kept(l: LoginKept) -> core::HomeLogin {
    core::HomeLogin {
        name: l.name,
        salt: l.salt,
        rounds: l.rounds,
        stored: l.stored,
    }
}
/// For a device without a Home. The codes "name" and "short".
pub fn make_login(name: String, password: String) -> Result<LoginKept, NoHome> {
    core::HomeLogin::new(&name, &password)
        .map(|l| LoginKept {
            name: l.name,
            salt: l.salt,
            rounds: l.rounds,
            stored: l.stored,
        })
        .map_err(no)
}

/// What answers at this address.
pub fn home_at(address: String) -> Result<FoundHome, NoHome> {
    core::hello(&address, Duration::from_secs(4))
        .map(found)
        .map_err(no)
}

/// LectusPlay Home inside this app.
pub struct HomeHereOut {
    pub on: bool,
    /// Where other devices find it; empty without a network.
    pub address: String,
}
/// Starts it. The code "port" when another program has the port.
pub fn home_here_start(data: String, port: u16, name: String) -> Result<(), NoHome> {
    crate::here::start(data.into(), port, name).map_err(|(code, words)| NoHome {
        code: code.into(),
        words,
    })
}
/// Comes back when everything is written and the port is free.
pub fn home_here_stop() {
    crate::here::stop();
}
#[frb(sync)]
pub fn home_here_state() -> HomeHereOut {
    let a = crate::here::address();
    HomeHereOut {
        on: a.is_some(),
        address: a.unwrap_or_default(),
    }
}
/// Lets this device join the home it is itself; "" when none is needed.
#[frb(sync)]
pub fn home_here_key() -> String {
    crate::here::key()
}

fn pause(c: &Cancel, ms: u64) {
    for _ in 0..ms / 100 {
        if c.is_cancelled() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The name of a service on every device, from `xtream\n<user>\n<password>` and so on.
#[frb(sync)]
pub fn service_sid(of: String) -> String {
    core::sid(&of)
}
/// What is kept of a PIN (`pin|<who>` in docs/home.md): takes a moment, on purpose. The salt is 32 hex digits. Null when it is not hex.
pub fn pin_hash(pin: String, salt: String) -> Option<String> {
    core::pin_hash(&pin, &salt)
}
/// Whether a link may name this address.
#[frb(sync)]
pub fn near_address(at: String) -> bool {
    core::is_near(&at)
}
/// None when nobody can have typed this as an address.
#[frb(sync)]
pub fn typed_address(typed: String) -> Option<String> {
    core::home_address(&typed)
}

/// A title of a record: its key and that of the version that played, with the numbers of this device ("" when it does not have the service), and its name.
pub struct PlaceIn {
    pub key: String,
    pub version: String,
    pub kind: u8,
    pub name: String,
    pub year: i32,
}

pub struct PlaceOut {
    /// The entry that stands for the title here.
    pub title: TitleOut,
    /// The version, when this device has it.
    pub version: String,
}

/// Where titles of other devices are here: the same, or by the version that played, or by name and year. None when this device does not have them.
pub fn home_places(core: &Core, all: Vec<PlaceIn>) -> Vec<Option<PlaceOut>> {
    let c = core.all();
    let mut names: HashMap<u8, HashMap<String, Vec<core::Title>>> = HashMap::new();
    all.into_iter()
        .map(|p| {
            let head = |k: &str| c.find_key(k).and_then(|t| c.head(t.number));
            let version = if c.find_key(&p.version).is_some() {
                p.version.clone()
            } else {
                String::new()
            };
            let t = head(&p.key).or_else(|| head(&p.version)).or_else(|| {
                let of = |kind| Filter {
                    kind,
                    order: Order::Service,
                    ..Default::default()
                };
                let kind = [Kind::Live, Kind::Movie, Kind::Series][p.kind.min(2) as usize];
                let l = names.entry(p.kind).or_insert_with(|| {
                    let mut m: HashMap<String, Vec<core::Title>> = HashMap::new();
                    for t in c.list_titles(&of(kind), 0, usize::MAX).0 {
                        m.entry(core::group_key(&t.name)).or_default().push(t);
                    }
                    m
                });
                let l = l
                    .get(&core::group_key(&p.name))
                    .filter(|_| !p.name.is_empty())?;
                l.iter()
                    .find(|t| t.year == p.year)
                    .or_else(|| l.iter().find(|t| t.year == 0 || p.year == 0))
                    .cloned()
            })?;
            Some(PlaceOut {
                title: plain(t),
                version,
            })
        })
        .collect()
}

/// A QR code: which of its squares are dark, row after row; it is as wide as it is high. Empty when it does not fit.
#[frb(sync)]
pub fn qr(text: String) -> Vec<bool> {
    let Ok(q) = qrcodegen::QrCode::encode_text(&text, qrcodegen::QrCodeEcc::Medium) else {
        return vec![];
    };
    let n = q.size();
    (0..n * n).map(|i| q.get_module(i % n, i / n)).collect()
}
