//! 50,000 files. Not run with the others: cargo test --release --test many -- --ignored --nocapture

mod home;
use home::*;

/// Megabytes this program holds now.
fn memory() -> u64 {
    let s = fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find_map(|l| l.strip_prefix("VmRSS:")).and_then(|l| l.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}

#[test]
#[ignore]
fn fifty_thousand() {
    let d = Dir::new();
    let mut n = 0;
    for f in 0..14_000 {
        let name = format!("Film number {f} ({})", 1920 + f % 100);
        d.put(&format!("{}/{name}/{name}.mkv", f % 26), "");
        n += 1;
    }
    'all: for s in 0.. {
        for (season, e) in (1..7).flat_map(|x| (1..21).map(move |e| (x, e))) {
            d.put(&format!("Shows/Log number {s}/Season {season}/Log number {s} S{season:02}E{e:02}.mkv"), "");
            n += 1;
            if n == 50_000 {
                break 'all;
            }
        }
    }
    let start = memory();
    let say = |what: &str, t: Instant| println!("{what}: {:.2} s, {} MB more than at the start", t.elapsed().as_secs_f32(), memory() - start);
    let l = open(&d, "");
    let t = Instant::now();
    l.begin();
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(600), "{what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    wait("the first look", &|| l.counts().episodes == 36_000);
    say("the first look, all titles there", t);
    wait("all read", &|| l.read.load(SeqCst) == 50_000);
    wait("all shown", &|| l.shelf().items.iter().flat_map(|i| &i.files).all(|f| f.inside.ms > 0));
    say("every file read by a program that takes no time", t);
    for (what, all) in [("a full look at nothing new", false), ("again", false)] {
        let (t, n) = (Instant::now(), l.told.lock().unwrap().len());
        l.scan(None, all);
        wait(what, &|| l.told.lock().unwrap()[n..].iter().any(|e| matches!(e, Event::Scan(s) if s.words == "Looking for files")) && !l.state().on);
        say(what, t);
    }
    let t = Instant::now();
    d.put("New film (2020).mkv", "x");
    l.scan(None, false);
    wait("one new film", &|| l.counts().movies == 14_001);
    say("one new film", t);
    let id = named(&l, Sort::Movie, "New film").id.clone();
    let t = Instant::now();
    l.hand(&id, serde_json::json!({"name": "Newer film"})).unwrap();
    say("a change by hand", t);
    let t = Instant::now();
    drop(l);
    say("the end", t);
    let index = fs::metadata(d.0.join("data/library/index")).unwrap().len();
    println!("the index has {} MB", index >> 20);
    // A program of its own, as the memory of this one was used before.
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["the_next_start", "--exact", "--ignored", "--nocapture"]).env("LP_MANY", &d.0).status().unwrap();
    assert!(o.success());
}

#[test]
#[ignore]
fn the_next_start() {
    let Some(at) = std::env::var_os("LP_MANY") else { return };
    let d = std::mem::ManuallyDrop::new(Dir(at.into()));
    let (start, t) = (memory(), Instant::now());
    let l = open(&d, "");
    println!("the next start, until the shelf is there: {:.2} s, {} MB", t.elapsed().as_secs_f32(), memory() - start);
    assert_eq!((l.counts().movies, l.counts().episodes), (14_001, 36_000));
    let t = Instant::now();
    l.begin();
    until("a look", || l.state().last > 0);
    println!("and the first look: {:.2} s, {} MB", t.elapsed().as_secs_f32(), memory() - start);
}

/// 2,000 albums with 10 songs each, and a cover of 200 KB in every song.
#[test]
#[ignore]
fn twenty_thousand_songs() {
    use lofty::config::WriteOptions;
    use lofty::picture::{MimeType, Picture as Cover, PictureType};
    use lofty::tag::{ItemKey, Tag, TagExt, TagType};
    let d = Dir::new();
    let mut frame = vec![0u8; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
    let (sound, mut cover) = (frame.repeat(200), jpeg(300, 300));
    cover.resize(200_000, 0);
    for a in 0..2000 {
        let (who, album) = (format!("Artist number {}", a / 4), format!("Album number {a}"));
        for n in 1..11 {
            let way = format!("{who}/{album}/{n:02}.mp3");
            d.put(&way, &sound);
            let mut t = Tag::new(TagType::Id3v2);
            let title = format!("Song {n} of {a}");
            for (k, v) in [
                (ItemKey::TrackTitle, title.as_str()),
                (ItemKey::AlbumTitle, &album),
                (ItemKey::AlbumArtist, &who),
                (ItemKey::TrackArtist, &who),
                (ItemKey::TrackNumber, &n.to_string()),
                (ItemKey::Genre, "Folk"),
                (ItemKey::RecordingDate, "1999"),
            ] {
                t.insert_text(k, v.to_string());
            }
            t.push_picture(Cover::unchecked(cover.clone()).pic_type(PictureType::CoverFront).mime_type(MimeType::Jpeg).build());
            t.save_to_path(d.films().join(way), WriteOptions::default()).unwrap();
        }
    }
    let start = memory();
    let l = open(&d, "");
    l.change_folder("films", None, None, Some(FolderKind::Music)).unwrap();
    let t = Instant::now();
    let say = |what: &str, t: Instant| println!("{what}: {:.2} s, {} MB more than at the start", t.elapsed().as_secs_f32(), memory() - start);
    l.begin();
    let wait = |f: &dyn Fn() -> bool| {
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(600));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    wait(&|| l.counts().songs == 20_000);
    say("all songs there", t);
    wait(&|| l.counts().albums > 0);
    say("the first albums", t);
    wait(&|| l.counts().albums == 2000 && l.shelf().items.iter().all(|i| i.sort != Sort::Song || i.more.is_some()));
    say("all songs read", t);
    let t = Instant::now();
    l.scan(None, false);
    std::thread::sleep(Duration::from_millis(20));
    until("a look", || !l.state().on);
    say("a full look at nothing new", t);
    drop(l);
    println!("the index has {} MB", fs::metadata(d.0.join("data/library/index")).unwrap().len() >> 20);
}
