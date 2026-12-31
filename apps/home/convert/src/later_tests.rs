use super::*;
use crate::marks::tests::episode;
use crate::tests::{Dir, dir, ff, tools};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};

const SOON: Duration = Duration::from_secs(90);

fn film(key: &str, (path, inside): (PathBuf, Inside)) -> Film {
    let m = fs::metadata(&path).unwrap();
    Film { key: key.into(), path, inside, size: m.len(), changed: 7, added: 0, marked: false, song: false }
}
fn open(d: &Dir, busy: &Arc<AtomicBool>, set: Settings) -> (Arc<Later>, Receiver<Told>) {
    let all = Converter::open(d.0.join("work"), d.0.join("tools"), Settings { hardware: Hardware::Off, later: if set.later == When::Night { When::Quiet } else { set.later }, ..set });
    let (busy, (tell, told)) = (busy.clone(), channel());
    let tell = Mutex::new(tell);
    let clock = Box::new(|| (time(), 12));
    let told_to = Box::new(move |t| drop(lock(&tell).send(t)));
    (Later::open_with(all, d.0.join("later"), Box::new(move || busy.load(Ordering::SeqCst)), told_to, clock, Duration::from_millis(200)), told)
}
/// Waits until there is nothing left to do.
fn done(l: &Later, films: usize) {
    let end = Instant::now() + SOON;
    while lock(&l.now).fresh || lock(&l.now).kept.len() != films || l.next().0.is_some() || !l.doing().what.is_empty() || l.doing().left > 0 {
        assert!(Instant::now() < end, "{:?}", l.doing());
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn when(p: &Path) -> SystemTime {
    fs::metadata(p).unwrap().modified().unwrap()
}
#[test]
fn a_season_that_grows() {
    let d = dir("later");
    let busy = Arc::new(AtomicBool::new(true));
    let key = |n: usize| format!("{n:032x}");
    let one = |n: usize| film(&key(n), episode(&d, n, &[(n as u64 + 1, 8 + 3 * n as u32, 1.), (100, 25, 0.8), (n as u64 + 20, 110, 1.)], ""));
    let mut l: Vec<Film> = (0..4).map(one).collect();
    let (later, told) = open(&d, &busy, Settings::default());
    later.want(vec![vec![Film { key: "../../x".into(), ..Film::default() }], l[..3].to_vec()]);
    // Somebody watches: nothing is done.
    assert!(told.recv_timeout(Duration::from_secs(2)).is_err());
    assert_eq!((later.doing().waits, later.doing().left), ("busy", 3));
    busy.store(false, Ordering::SeqCst);
    // Somebody comes in the middle, and what was heard until then is kept.
    let heard = |n: usize| folder(&d.0.join("later"), &key(n)).unwrap().join("heard");
    let end = Instant::now() + SOON;
    while !heard(0).exists() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    later.stop();
    drop(later);
    // What it had heard is still there, and whose it is.
    let part = read_heard(&heard(0).with_file_name("")).unwrap();
    assert!(part.first.is_some() && Kept::read(&heard(0).with_file_name("")).size == l[0].size);
    let (later, told) = open(&d, &busy, Settings::default());
    later.want(vec![l[..3].to_vec()]);
    for n in 0..3 {
        let Told::Marks(k, m) = told.recv_timeout(SOON).unwrap() else { panic!() };
        assert!(k == key(n) && m.len() == 1 && m[0].kind == "intro" && m[0].from.abs_diff(8000 + 3000 * n as u64) < 700, "{k} {m:?}");
        assert_eq!(later.marks(&k), m);
    }
    done(&later, 3);
    // One more: only that one is heard.
    let before: Vec<_> = (0..3).map(|n| when(&heard(n))).collect();
    l.iter_mut().take(3).for_each(|f| f.marked = true);
    later.want(vec![l.clone()]);
    assert!(matches!(told.recv_timeout(SOON).unwrap(), Told::Marks(k, _) if k == key(3)));
    done(&later, 4);
    assert_eq!(before, (0..3).map(|n| when(&heard(n))).collect::<Vec<_>>());
    later.stop();
    // After a restart there is nothing to do; who lost the marks gets them again.
    let (later, told) = open(&d, &busy, Settings::default());
    l[1].marked = false;
    l[3].marked = true;
    later.want(vec![l.clone()]);
    assert!(matches!(told.recv_timeout(SOON).unwrap(), Told::Marks(k, _) if k == key(1)));
    done(&later, 4);
    assert!(told.try_recv().is_err());
    // One that nobody knows any more is only noted at first.
    later.want(vec![l[..3].to_vec()]);
    done(&later, 3);
    let gone = folder(&d.0.join("later"), &key(3)).unwrap();
    assert!(Kept::read(&gone).gone > 0);
    let k = Kept { gone: 1, ..Kept::read(&gone) };
    k.write(&gone).unwrap();
    later.want(vec![l[..3].to_vec()]);
    done(&later, 3);
    let end = Instant::now() + SOON;
    while gone.exists() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn pictures_ahead_of_time() {
    let d = dir("ahead");
    let note = d.0.join("c.txt");
    fs::write(&note, ";FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=30000\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=30000\nEND=70000\n").unwrap();
    let to = d.0.join("a.mkv");
    // The second chapter begins black.
    let how = "drawbox=c=black:t=fill:enable=between(t\\,29\\,34)";
    ff(&format!("-f lavfi -i testsrc2=s=640x360:r=25:d=70 -i {} -map_metadata 1 -map 0 -vf '{how}' -c:v libx264 -preset ultrafast -g 50 {}", note.display(), to.display()));
    let i = probe(&tools(), &to).unwrap();
    assert_eq!(i.chapters.len(), 2);
    let (a, b, gone) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
    let good = film(&a, (to.clone(), i.clone()));
    fs::write(d.0.join("no.mkv"), "no film").unwrap();
    let bad = film(&b, (d.0.join("no.mkv"), i.clone()));
    let away = Film { key: gone.clone(), path: d.0.join("off/x.mkv"), ..good.clone() };
    let busy = Arc::default();
    let (later, told) = open(&d, &busy, Settings { marks: false, ..Settings::default() });
    later.want(vec![vec![bad.clone()], vec![away], vec![good.clone()]]);
    later.soon(&a);
    assert_eq!(told.recv_timeout(SOON).unwrap(), Told::Pictures(a.clone()));
    done(&later, 3);
    let t = later.tiles(&a).unwrap();
    assert_eq!((t.count, t.sheets, t.wide, t.high, t.every_ms), (7, 1, 320, 180, 10_000));
    assert!(later.sheet(&a, 0).unwrap().is_file() && later.sheet(&a, 1).is_none());
    let size = |n: u32| fs::metadata(later.chapter(&a, n).unwrap()).unwrap().len();
    assert!(size(0) > 4000 && size(1) > 4000 && later.chapter(&a, 2).is_none(), "{} {}", size(0), size(1));
    assert!(later.doing().bytes > 10_000);
    // A broken one is not tried again at once, one that is away is not counted as broken.
    let k = |key: &str| later.kept(key).unwrap();
    assert!(k(&b).no_pictures.tries == 1 && !k(&b).no_pictures.words.is_empty() && k(&gone).no_pictures.tries == 0);
    assert!(told.try_recv().is_err() && later.tiles(&b).is_none() && later.tiles("../../etc").is_none());
    // Another film in the same place.
    later.want(vec![vec![Film { changed: 8, ..good.clone() }]]);
    assert_eq!(told.recv_timeout(SOON).unwrap(), Told::Pictures(a.clone()));
    // No room, and switched off.
    done(&later, 1);
    later.all.set_settings(Settings { later_gb: 0, later: When::Quiet, ..Settings::default() });
    later.want(vec![vec![Film { changed: 9, ..good.clone() }]]);
    done(&later, 1);
    assert!(later.tiles(&a).is_none());
    later.all.set_settings(Settings { later: When::Never, ..Settings::default() });
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!((later.doing().waits, later.doing().left), ("never", 1));
}

/// Old films wait for the night, new ones only until it is quiet.
#[test]
fn by_night() {
    let d = dir("night");
    let to = d.0.join("a.mkv");
    ff(&format!("-f lavfi -i testsrc2=s=320x180:r=25:d=20 -c:v mpeg4 {}", to.display()));
    let i = probe(&tools(), &to).unwrap();
    let day = 1_000 * DAY;
    let one = |c: &str, added: i64| Film { added, ..film(&c.repeat(32), (to.clone(), i.clone())) };
    let clock = Arc::new(Mutex::new((day, 12i8)));
    let (tell, told) = channel();
    let (tell, own) = (Mutex::new(tell), clock.clone());
    let all = Converter::open(d.0.join("work"), d.0.join("tools"), Settings { hardware: Hardware::Off, ..Settings::default() });
    assert_eq!(all.settings().later, When::Night);
    let later = Later::open_with(all, d.0.join("later"), Box::new(|| false), Box::new(move |t| drop(lock(&tell).send(t))), Box::new(move || *lock(&own)), Duration::from_millis(100));
    let is = |c: &str| assert_eq!(told.recv_timeout(SOON).unwrap(), Told::Pictures(c.repeat(32)));
    let none = |left: usize| {
        assert!(told.recv_timeout(Duration::from_millis(1500)).is_err());
        assert_eq!((later.doing().waits, later.doing().left), ("night", left));
    };
    later.want(vec![vec![one("a", 0)], vec![one("b", day - DAY)], vec![one("c", day - 3 * DAY)]]);
    is("b");
    later.soon(&"c".repeat(32));
    none(2);
    // At one the old ones begin, what somebody asked for first.
    *lock(&clock) = (day, 0);
    none(2);
    *lock(&clock) = (day, 1);
    is("c");
    is("a");
    // At six it is over.
    *lock(&clock) = (day, 6);
    later.want(vec![vec![one("d", 0)]]);
    none(1);
    // A season is only heard by day when all of it is new, or was heard before.
    let l = |k: &[Option<i64>]| (0..k.len()).map(|n| Film { added: k[n].unwrap_or(0), ..one(&n.to_string(), 0) }).collect::<Vec<_>>();
    let may = |l: Vec<Film>| {
        lock(&later.now).films = Arc::new(vec![l]);
        matches!(later.next().0, Some(Job::Marks(..)))
    };
    assert!(may(l(&[Some(day), Some(day)])) && !may(l(&[None, Some(day)])) && !may(l(&[None, None])));
    lock(&later.now).kept.insert("0".repeat(32), Kept { with: Some(1), ..Kept::default() });
    assert!(may(l(&[None, Some(day)])) && !may(l(&[None, None])));
    // By choice always.
    later.all.set_settings(Settings { later: When::Quiet, ..later.all.settings() });
    assert!(may(l(&[None, None])));
}

/// Songs are only measured, and once.
#[test]
fn how_loud_songs_are() {
    let d = dir("loud");
    let path = d.0.join("a.flac");
    ff(&format!("-f lavfi -i sine=f=440:r=44100:d=5 {}", path.display()));
    let inside = probe(&tools(), &path).unwrap();
    let one = Film { song: true, ..film(&format!("{:032x}", 9), (path, inside)) };
    let (later, told) = open(&d, &Arc::default(), Settings::default());
    later.want(vec![vec![one.clone()]]);
    done(&later, 1);
    let gain = later.loud(&one.key).unwrap();
    assert!((-30. ..30.).contains(&gain) && told.try_recv().is_err() && later.tiles(&one.key).is_none());
    later.stop();
    let (later, _told) = open(&d, &Arc::default(), Settings { later: When::Never, ..Settings::default() });
    later.want(vec![vec![one.clone()]]);
    done(&later, 1);
    assert_eq!(later.loud(&one.key), Some(gain));
}
