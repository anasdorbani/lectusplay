use super::*;
use crate::tests::{Dir, dir, ff, tools};
use std::path::Path;
use std::sync::atomic::AtomicI64;
use std::sync::mpsc::{Receiver, channel};

const SOON: Duration = Duration::from_secs(100);

fn film(d: &Dir, name: &str, seconds: u32, key: &str) -> Film {
    let to = d.0.join(name);
    fs::write(d.0.join("s.srt"), "1\n00:00:01,000 --> 00:00:04,000\nWords\n").unwrap();
    let sound = format!("-f lavfi -i sine=f=440:r=48000:d={seconds}");
    ff(&format!(
        "-f lavfi -i testsrc2=s=1280x720:r=25:d={seconds} {sound} {sound} -i {}/s.srt -map 0 -map 1 -map 2 -map 3 -c:v mpeg4 -b:v 8M -c:a ac3 -b:a 448k -metadata:s:a:1 language=fre {}",
        d.0.display(),
        to.display()
    ));
    Film { key: key.repeat(32), inside: probe(&tools(), &to).unwrap(), size: fs::metadata(&to).unwrap().len(), path: to, ..Film::default() }
}
fn open(d: &Dir, clock: &Arc<AtomicI64>) -> (Arc<Loads>, Receiver<(Load, Vec<String>)>) {
    let all = Converter::open(d.0.join("work"), d.0.join("tools"), Settings { hardware: Hardware::Off, software_threads: 2, ..Settings::default() });
    let ((tell, told), clock) = (channel(), clock.clone());
    let tell = Mutex::new(tell);
    let told_to = Box::new(move |l: &Load, w: &[String]| drop(lock(&tell).send((l.clone(), w.to_vec()))));
    (Loads::open_with(all, d.0.join("loads"), told_to, Box::new(move || clock.load(Ordering::SeqCst))), told)
}
fn until(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + SOON;
    while !f() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// How much every program that reads this film has worked, in hundredths of a second.
fn work(film: &Path) -> u64 {
    let name = film.to_string_lossy();
    let all = fs::read_dir("/proc").into_iter().flatten().flatten().filter(|p| fs::read(p.path().join("cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).contains(&*name)));
    let one = |s: String| s.rsplit(')').next()?.split_whitespace().skip(11).take(2).map(|n| n.parse::<u64>().ok()).sum::<Option<u64>>();
    all.filter_map(|p| one(fs::read_to_string(p.path().join("stat")).ok()?)).sum()
}
fn small(f: &Film) -> Order {
    Order { film: f.clone(), can: Can::all(), size: Size::Small, ..Order::default() }
}

#[test]
fn three_sizes() {
    let v = |codec: &str, high: u32, bitrate: u64| Stream { codec: codec.into(), wide: high * 16 / 9, high, fps: 24., bits: 8, shape: 1., bitrate, ..Stream::default() };
    let a = |index: u32, codec: &str, channels: u8| Stream { index, what: What::Audio, codec: codec.into(), channels, rate: 48_000, bitrate: 1_500_000, ..Stream::default() };
    let words = Stream { index: 3, what: What::Subtitle, codec: "hdmv_pgs_subtitle".into(), ..Stream::default() };
    let order = |l: Vec<Stream>, bits: u64| Order {
        film: Film { inside: Inside { container: "matroska".into(), ms: 7_200_000, bitrate: bits, streams: l, ..Inside::default() }, size: bits / 8 * 7200, ..Film::default() },
        can: Can::all(),
        ..Order::default()
    };
    let set = Settings::default();
    let gb = |o: &Order| offers(o, &set).iter().map(|x| (x.bytes as f64 / 1e9, x.same)).collect::<Vec<_>>();
    // As on the board: 18 GB, about 4 and about 1.5.
    let hdr = Stream { range: Range::Hdr10, bits: 10, ..v("hevc", 2160, 17_000_000) };
    let large = order(vec![hdr, a(1, "truehd", 8), a(2, "dts", 6), words], 20_000_000);
    let l = gb(&large);
    println!("{l:?}");
    assert!(l[0] == (18., true) && (3.2..4.4).contains(&l[1].0) && !l[1].1 && (1.1..1.6).contains(&l[2].0) && !l[2].1);
    // One that is small already stays as it is.
    assert!(gb(&order(vec![v("h264", 720, 1_800_000), a(1, "aac", 2)], 2_000_000)).iter().all(|x| x.1));
    let l = gb(&order(vec![v("h264", 1080, 5_800_000), a(1, "aac", 2)], 6_000_000));
    assert!(l[0].1 && l[1].1 && !l[2].1);
    // So many lines as look good with these bits, whatever it was made from.
    let lines = |codec: &str, set: &Settings, size| match plan(&Order { size, ..order(vec![v(codec, 1080, 5_000_000), a(1, "aac", 2)], 6_000_000) }, set).0.video {
        VideoDo::To(p) => (p.codec, p.high),
        x => panic!("{x:?}"),
    };
    assert_eq!((lines("hevc", &set, Size::Small), lines("h264", &set, Size::Small)), (("h264".into(), 480), ("h264".into(), 480)));
    assert_eq!(lines("hevc", &Settings { hevc: true, ..Settings::default() }, Size::Small), ("hevc".into(), 720));
    // A browser cannot open it: packed for the best size, and the picture stays.
    let web = Order { can: Can::browser(false), ..order(vec![v("h264", 1080, 8_000_000), a(1, "dts", 6)], 9_500_000) };
    let (p, bytes) = plan(&web, &set);
    assert!(p.how == How::Packed && p.video == VideoDo::Copy && bytes < web.film.size);
    // Pictures of words are drawn when the film is made anew, and stay in it otherwise.
    let with = |size| plan(&Order { size, subtitle: Some(Sub::Inside(3)), ..large.clone() }, &set).0;
    assert!(with(Size::Best).how == How::AsItIs && with(Size::Good).subtitles == SubDo::Burn(Sub::Inside(3)));
}

#[test]
fn one_after_the_other() {
    let d = dir("loads");
    let clock = Arc::new(AtomicI64::new(1000 * DAY));
    let (a, b) = (film(&d, "a.mkv", 60, "a"), film(&d, "b.mkv", 20, "b"));
    let (l, told) = open(&d, &clock);
    // As it is: nothing to wait for.
    let best = l.ask("phone", Order { size: Size::Best, ..small(&a) }).unwrap();
    assert!(best.id.is_empty() && best.state == State::Ready && best.bytes == a.size && l.of("phone").is_empty());
    let one = l.ask("phone", small(&a)).unwrap();
    assert_eq!(l.ask("tablet", small(&a)).unwrap().id, one.id);
    let two = l.ask("phone", small(&b)).unwrap();
    let of = |id: &str| l.everything().into_iter().find(|x| x.id == id).unwrap();
    until("it begins", || of(&one.id).part > 0.02);
    assert_eq!((of(&two.id).state, of(&two.id).before, l.file("phone", &one.id)), (State::Waits, 1, None));

    // Somebody plays: it stands still, and then goes on where it was.
    let plan = decide(&b.inside, &Can::browser(false), &Want::default(), &l.all.settings());
    let s = l.all.session("k", &b.path, &b.inside, &plan, &Want::default()).unwrap();
    s.piece(0).unwrap();
    until("it waits", || of(&one.id).waits == "busy");
    let part = of(&one.id).part;
    std::thread::sleep(Duration::from_secs(2));
    let before = work(&a.path);
    std::thread::sleep(Duration::from_secs(1));
    println!("ffmpeg worked {} and then {} hundredths of a second", before, work(&a.path) - before);
    assert!(!cfg!(target_os = "linux") || (before > 0 && work(&a.path) - before <= 5));
    assert!(of(&one.id).part == part && part < 0.9 && l.all.busy(), "{part}");
    l.all.stop("k");
    until("it goes on", || of(&one.id).part > part);

    // Home ends in the middle: the same one begins anew.
    l.stop();
    drop(l);
    let names = || fs::read_dir(d.0.join("loads")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
    assert_eq!(names(), ["list.json"]);
    fs::write(d.0.join("loads").join(format!("{}.mp4.part", one.id)), "half").unwrap();
    fs::write(d.0.join("loads/0123456789abcdef.mp4"), "nobody knows it").unwrap();
    let (l, told2) = open(&d, &clock);
    assert!(told.try_recv().is_err() && !names().contains(&"0123456789abcdef.mp4".to_string()));
    let (x, who) = told2.recv_timeout(SOON).unwrap();
    assert!(x.id == one.id && x.state == State::Ready && who == ["phone", "tablet"], "{x:?}");
    let f = l.file("tablet", &one.id).unwrap();
    assert!(l.file("other", &one.id).is_none() && l.file("tablet", &two.id).is_none());
    let i = probe(&tools(), &f).unwrap();
    println!("{} of {} bytes, thought {}", x.bytes, a.size, one.bytes);
    assert!(i.container == "mp4" && i.ms.abs_diff(a.inside.ms) < 200 && i.picture().unwrap().codec == "h264");
    assert_eq!((i.of(What::Audio).count(), i.of(What::Subtitle).count()), (2, 1));
    assert!(x.bytes < a.size / 3 && x.bytes < one.bytes * 5 / 4 && x.bytes == fs::metadata(&f).unwrap().len());
    assert_eq!(told2.recv_timeout(SOON).unwrap().0.id, two.id);

    // Three days after the last one has it, it goes. One that nobody fetched stays for two weeks.
    l.had("phone", &one.id);
    clock.fetch_add(4 * DAY, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(2500));
    assert!(f.is_file());
    l.had("tablet", &one.id);
    clock.fetch_add(4 * DAY, Ordering::SeqCst);
    until("it goes", || !f.exists());
    assert!(l.of("phone").iter().map(|x| &x.id).eq([&two.id]));
    clock.fetch_add(8 * DAY, Ordering::SeqCst);
    until("the other goes, too", || l.everything().is_empty());
    assert_eq!(names(), ["list.json"]);
}

#[test]
fn no_room_and_broken_ones() {
    let d = dir("room");
    let clock = Arc::new(AtomicI64::new(1000 * DAY));
    let a = film(&d, "a.mkv", 10, "a");
    let (l, told) = open(&d, &clock);
    l.all.set_settings(Settings { loads_gb: 0, ..l.all.settings() });
    assert!(l.ask("phone", small(&a)).unwrap_err().contains("room"));
    l.all.set_settings(Settings { loads_gb: 1, ..l.all.settings() });
    // A large one lies there, and its device does not have it yet.
    let old = "00000000000000aa";
    let put = |had: i64| {
        fs::write(d.0.join("loads").join(format!("{old}.mp4")), "x").unwrap();
        let one = One { who: [("tv".to_string(), had)].into(), state: State::Ready, bytes: GB, ready: 1000 * DAY, ..One::default() };
        lock(&l.now).all.insert(old.into(), one);
    };
    fs::create_dir_all(d.0.join("loads")).unwrap();
    put(0);
    let one = l.ask("phone", small(&a)).unwrap();
    until("no room", || l.of("phone")[0].waits == "full");
    // Now it has: there is room at once, not only after three days.
    l.had("tv", old);
    assert_eq!(told.recv_timeout(SOON).unwrap().0.id, one.id);
    assert!(l.of("tv").is_empty() && !d.0.join("loads").join(format!("{old}.mp4")).exists());

    // Broken, gone, and not wanted any more.
    fs::write(d.0.join("no.mkv"), "no film").unwrap();
    let bad = Film { key: "b".repeat(32), path: d.0.join("no.mkv"), ..a.clone() };
    let id = l.ask("phone", small(&bad)).unwrap().id;
    let (x, _) = told.recv_timeout(SOON).unwrap();
    assert!(x.id == id && x.state == State::Failed && !x.words.is_empty());
    println!("{}", x.words);
    let gone = Film { key: "c".repeat(32), path: d.0.join("off/x.mkv"), ..a.clone() };
    let id = l.ask("phone", small(&gone)).unwrap().id;
    until("away", || l.of("phone").iter().any(|x| x.id == id && x.waits == "away"));
    l.stop_one("phone", &id);
    l.stop_one("phone", "../../etc");
    assert!(l.of("phone").iter().all(|x| x.id != id) && l.file("phone", "../x").is_none());
    // Stopped in the middle, by the only one who wanted it.
    let long = film(&d, "l.mkv", 60, "d");
    let id = l.ask("phone", small(&long)).unwrap().id;
    until("it begins", || l.everything().iter().any(|x| x.id == id && x.part > 0.02));
    l.stop_one("phone", &id);
    until("it is gone", || !l.all.making.load(Ordering::SeqCst) && fs::read_dir(d.0.join("loads")).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().contains(&id)));
    assert!(told.try_recv().is_err());
}
