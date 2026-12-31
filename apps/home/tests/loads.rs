//! Films to take along: the queue of a device (apps/core/src/loads.rs) against the real program and its ffmpeg. All names are invented.
#![cfg(not(any(target_os = "android", target_os = "ios")))]

use lectusplay_core::jellyfin::{Device, MediaServer, Plays};
use lectusplay_core::*;
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HOME: u16 = 2;

struct Program {
    run: Option<Child>,
    port: u16,
    dir: PathBuf,
}
impl Drop for Program {
    fn drop(&mut self) {
        self.stop();
        let _ = fs::remove_dir_all(&self.dir);
    }
}
impl Program {
    fn stop(&mut self) {
        if let Some(mut c) = self.run.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    fn start(&mut self) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lectusplay-home"));
        c.arg("--data").arg(self.dir.join("data")).arg("--port").arg(self.port.to_string()).arg("--films").arg(self.dir.join("films"));
        // Nobody outside is asked: nothing listens there.
        c.env("HOME_OUTSIDE", "http://127.0.0.1:9").env("HOME_FOUND_PORT", "0").env("HOME_SCREENS", "off");
        self.run = Some(c.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
        wait("Home answers", || TcpStream::connect(("127.0.0.1", self.port)).is_ok());
    }
}
fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(90);
    while !f() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}
fn ff(args: &str, to: &Path) {
    let ok = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-y"]).args(args.split(' ')).arg(to).status();
    assert!(ok.unwrap().success());
}
fn streams(f: &Path) -> Vec<String> {
    let o = Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_name", "-of", "csv=p=0"]).arg(f).output().unwrap();
    String::from_utf8(o.stdout).unwrap().split_whitespace().map(|s| s.trim_end_matches(',').to_string()).collect()
}
/// A part at the end of an MP4 that nobody has to read.
fn filled(f: &Path, long: usize, with: u8) {
    let mut b = fs::read(f).unwrap();
    b.extend((long as u32 + 8).to_be_bytes());
    b.extend(b"free");
    b.resize(b.len() + long, with);
    fs::write(f, b).unwrap();
}

/// A phone in that home.
struct Phone {
    home: Home,
    all: AtomicBool,
    free: AtomicU64,
    net: Mutex<LoadNet>,
}
impl LoadWorld for Phone {
    fn now(&self) -> i64 {
        now()
    }
    fn net(&self) -> LoadNet {
        *self.net.lock().unwrap()
    }
    fn free(&self, _: &Path) -> Option<u64> {
        Some(self.free.load(SeqCst))
    }
    fn server(&self, service: u16, who: &str) -> Option<Result<Arc<MediaServer>, Problem>> {
        let plays = Plays::read("video=h264;audio=aac;boxes=mp4;channels=2");
        let d = Device { id: "p1".into(), name: "Phone".into(), version: "1.0".into(), all: self.all.load(SeqCst), plays };
        Some(self.home.way().map(|(a, t)| Arc::new(MediaServer::home(service, &a, &t, who, d))).map_err(|_| Problem::server("Home does not answer.", "No answer")))
    }
    fn film(&self, _: &LoadOf) -> Result<LoadFrom, Problem> {
        Err(Problem::server("", ""))
    }
    fn page(&self, _: &LoadOf, _: &Cancel) -> Result<LoadPage, Problem> {
        Err(Problem::server("", ""))
    }
    fn episodes(&self, _: u16, _: &str, _: &Cancel) -> Result<Vec<Episode>, Problem> {
        Ok(vec![])
    }
    fn may(&self, _: &str, _: &LoadOf) -> bool {
        true
    }
    fn place(&self, _: &str, _: &LoadOf) -> Option<LoadPlace> {
        None
    }
}
fn change(key: &str, value: Option<&str>, time: i64) -> HomeChange {
    HomeChange { key: key.into(), time, value: value.map(String::from), ..HomeChange::default() }
}

#[test]
fn a_phone_takes_films_along() {
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        return eprintln!("no ffmpeg here");
    }
    let dir = std::env::temp_dir().join(format!("lp-take-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let gate = dir.join("films/The Copper Gate (1994)");
    let river = dir.join("films/A Quiet River (2003)");
    [&gate, &river].iter().for_each(|d| fs::create_dir_all(d).unwrap());
    let words = gate.join("The Copper Gate (1994).en.srt");
    fs::write(&words, "1\n00:00:01,000 --> 00:00:03,000\nThe gate is open.\n").unwrap();
    fs::copy(&words, dir.join("w.srt")).unwrap();
    let inside = format!("-f lavfi -i testsrc2=s=1280x720:r=24:d=40 -f lavfi -i sine=d=40 -i {} -c:v mpeg4 -b:v 9M -c:a ac3 -c:s srt", dir.join("w.srt").display());
    ff(&inside, &gate.join("The Copper Gate (1994).mkv"));
    fs::write(
        gate.join("movie.nfo"),
        "<movie><title>The Copper Gate</title><year>1994</year><plot>A gate of copper.</plot><mpaa>PG</mpaa><actor><name>Ada Bell</name><role>The keeper</role></actor></movie>",
    )
    .unwrap();
    ff("-f lavfi -i color=c=red:s=400x600 -frames:v 1", &gate.join("poster.jpg"));
    let file = river.join("A Quiet River (2003).mp4");
    ff("-f lavfi -i testsrc=s=320x180:r=12:d=20 -f lavfi -i sine=d=20 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac", &file);
    filled(&file, 250 << 20, 1);

    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut h = Program { run: None, port, dir: dir.clone() };
    h.start();
    let at = format!("127.0.0.1:{port}");
    let (home, other) = (Home::open(&dir.join("phone")).unwrap(), Home::open(&dir.join("tablet")).unwrap());
    home.join(&at, "", "", "Phone", "phone").unwrap();
    // The first is there, so somebody has to say yes to the second.
    let asked = other.ask_in(&at, "Tablet", "tablet").unwrap();
    home.answer(&asked.ask, true).unwrap();
    other.let_in(&asked, &Cancel::new()).unwrap();
    home.put(vec![change("person|0", Some(r#"{"name":"Mia","admin":true}"#), 0), change("person|7", Some(r#"{"name":"Leo"}"#), 0)]);
    home.sync().unwrap();
    let w = Arc::new(Phone { home, all: AtomicBool::new(false), free: AtomicU64::new(1 << 50), net: Mutex::new(LoadNet::Free) });
    let c = Cancel::new();
    let mut l = vec![];
    wait("the films are there", || {
        let m = w.server(HOME, "0").unwrap().unwrap();
        let list = m.everything(&c, &|_| ()).unwrap();
        let catalog = Catalog::new(vec![Arc::new(list)], &CatalogOptions::default());
        l = (0..10).filter_map(|i| catalog.get(i)).collect::<Vec<Title>>();
        l.len() == 2 && l.iter().all(|t| m.details(&t.id, &c).is_ok_and(|d| d.seconds > 0))
    });
    let of = |name: &str| {
        let t = l.iter().find(|t| t.name.contains(name)).unwrap_or_else(|| panic!("{l:?}"));
        LoadOf { service: HOME, kind: Kind::Movie, title: t.id.clone(), name: t.name.clone(), year: t.year, episode: None, song: None }
    };
    let open_queue = || Loads::open(&dir.join("queue"), &dir.join("phone-films"), w.clone()).unwrap();
    let mut q = open_queue();

    // ---- one that Home makes smaller, while Home and the app are killed in the middle
    let gate = of("Copper Gate");
    let sizes = w.server(HOME, "0").unwrap().unwrap().load_sizes(&gate.title, &c).unwrap();
    assert!(sizes.len() == 3 && sizes.iter().all(|s| s.bytes > 0 && !s.same) && sizes[2].bytes < sizes[1].bytes, "{sizes:?}");
    let ask = |who: &str, of: &LoadOf| LoadAsk { who: who.into(), of: of.clone(), size: Some(LoadSize::Small), ..LoadAsk::default() };
    let id = q.ask(ask("0", &gate)).unwrap();
    q.work(&c);
    h.stop();
    q.again();
    q.work(&c);
    assert_eq!(q.get("0", &gate).unwrap().state, LoadState::Waits);
    drop(q);
    h.start();
    q = open_queue();
    let mut making = false;
    wait("the smaller one is here", || {
        q.again();
        q.work(&c);
        let l = q.get("0", &gate).unwrap();
        assert_ne!(l.state, LoadState::Failed, "{l:?}");
        making |= l.state == LoadState::Making;
        l.state == LoadState::Here
    });
    println!("made here: {making}");
    let p = q.play(&id, "0").unwrap();
    assert_eq!(streams(&p.file), ["h264", "aac", "mov_text"], "with the subtitles that were inside");
    assert!(p.page.subtitles.len() == 1 && fs::read_to_string(&p.page.subtitles[0].url).unwrap().contains("The gate is open."), "and those beside it: {:?}", p.page.subtitles);
    assert!(Command::new("ffmpeg").args(["-v", "error", "-xerror", "-i"]).arg(&p.file).args(["-f", "null", "-"]).status().unwrap().success());
    let d = &p.page.details;
    assert_eq!((d.plot.as_str(), d.more.roles[0].name.as_str(), d.more.roles[0].part.as_str(), d.seconds), ("A gate of copper.", "Ada Bell", "The keeper", 40));
    assert_eq!(fs::read(&d.picture).unwrap()[..2], [0xff, 0xd8]);
    drop(p);

    // ---- the file itself, which is another one after a break
    w.all.store(true, SeqCst);
    let river = of("Quiet River");
    let id = q.ask(LoadAsk { size: Some(LoadSize::Best), ..ask("7", &river) }).unwrap();
    let half = |from: u64| {
        let c = Cancel::new();
        std::thread::scope(|t| {
            t.spawn(|| q.work(&c));
            wait("it began", || {
                let l = films(&dir.join("phone-films")).iter().filter(|f| f.ends_with("film.part")).map(|f| fs::metadata(f).map_or(0, |m| m.len())).sum::<u64>();
                l > from || q.play(&id, "7").is_some()
            });
            c.cancel();
        });
        q.get("7", &river).unwrap()
    };
    let l = half(0);
    println!("cut off at {:.0} %", l.part * 100.);
    let cut = l.state != LoadState::Here;
    let mut b = fs::read(&file).unwrap();
    let n = b.len();
    b[n - (250 << 20)..].fill(2);
    fs::write(&file, &b).unwrap();
    // The same length, so only the word of Home says that it is another one.
    for _ in 0..4 {
        q.again();
        q.work(&c);
    }
    let p = q.play(&id, "7").unwrap();
    assert!(!cut || fs::read(&p.file).unwrap() == b, "it is made of two files");
    drop(p);

    // ---- places without a connection: the later one wins, whoever comes home first
    other.sync().unwrap();
    let t = now();
    let at = |pos: i64| format!(r#"{{"name":"x","pos":{pos}}}"#);
    w.home.put(vec![change("seen|0|a:1:1", Some(&at(100)), t - 9000), change("seen|0|a:1:2", Some(&at(100)), t - 1000)]);
    other.put(vec![change("seen|0|a:1:1", Some(&at(500)), t - 5000), change("seen|0|a:1:2", Some(&at(500)), t - 5000)]);
    other.sync().unwrap();
    w.home.sync().unwrap();
    other.sync().unwrap();
    for h in [&w.home, &other] {
        let l = h.records();
        let of = |k: &str| l.iter().find(|r| r.key == k).unwrap().value.clone().unwrap();
        assert!(of("seen|0|a:1:1").contains("500") && of("seen|0|a:1:2").contains("100"), "{l:?}");
    }

    // ---- somebody is gone, then this phone
    other.put(vec![change("person|7", None, 0)]);
    other.sync().unwrap();
    w.home.sync().unwrap();
    let there: Vec<String> = w.home.records().iter().filter(|r| r.value.is_some()).filter_map(|r| r.key.strip_prefix("person|").map(String::from)).collect();
    q.people(&there.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(q.play(&id, "7").is_none() && films(&dir.join("phone-films")).len() == 1);
    let me = w.home.devices().unwrap().into_iter().find(|d| d.this).unwrap().id;
    other.let_go(&me).unwrap();
    assert!(matches!(w.home.sync(), Err(HomeProblem::Gone)) && w.home.status().removed);
    q.without(HOME);
    assert!(films(&dir.join("phone-films")).is_empty() && q.list("0").is_empty());
}

fn films(at: &Path) -> Vec<PathBuf> {
    let (dirs, files): (Vec<_>, Vec<_>) = fs::read_dir(at).into_iter().flatten().flatten().map(|f| f.path()).partition(|p| p.is_dir());
    dirs.iter().flat_map(|d| films(d)).chain(files.into_iter().filter(|f| f.file_stem().is_some_and(|s| s == "film"))).collect()
}
