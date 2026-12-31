//! With the real ffprobe, on small films made for this.

mod home;
use home::*;
use std::process::Command;

fn make(at: &Path, args: &[&str]) {
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    let o = Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).arg(at).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn real_files() {
    if !["ffmpeg", "ffprobe"].iter().all(|p| Command::new(p).arg("-version").output().is_ok()) {
        eprintln!("There is no ffmpeg here: nothing was tested.");
        return;
    }
    let d = Dir::new();
    fs::write(d.0.join("words.srt"), "1\n00:00:00,500 --> 00:00:01,500\nFog.\n").unwrap();
    fs::write(d.0.join("chapters"), ";FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=2000\ntitle=Intro\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=2000\nEND=4000\ntitle=The pier\n").unwrap();
    let (words, chapters) = (d.0.join("words.srt"), d.0.join("chapters"));
    make(
        &d.films().join("Lamps (2010)/Lamps (2010) - 2160p.mkv"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=10:d=4",
            "-f",
            "lavfi",
            "-i",
            "sine=d=4",
            "-i",
            words.to_str().unwrap(),
            "-i",
            chapters.to_str().unwrap(),
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:s",
            "-map_metadata",
            "3",
            "-metadata:s:a:0",
            "language=fre",
            "-metadata:s:s:0",
            "language=eng",
            "-c:v",
            "mpeg4",
            "-c:a",
            "aac",
            "-c:s",
            "srt",
        ],
    );
    make(&d.films().join("Log/Season 1/Log S01E01.mp4"), &["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=10:d=2", "-c:v", "mpeg4"]);
    d.put("Tide (1950).mkv", "this is no film");
    let o = Open { dir: d.0.join("data/library"), films: vec![d.films()], outside: "http://127.0.0.1:9".into(), told: Box::new(|_| ()) };
    let l = Library::open(o).unwrap();
    l.begin();
    until("the files", || l.shelf().items.iter().flat_map(|i| &i.files).filter(|f| f.inside.ms > 0 || !f.broken.is_empty()).count() == 3);
    let s = l.shelf();
    let file = |n: &str| s.items.iter().find(|i| !i.files.is_empty() && i.files[0].way.starts_with(n)).unwrap().files[0].clone();
    let f = file("Lamps");
    // What is in it counts, not what its name says.
    assert_eq!(f.label, "Standard");
    assert!((3900..4300).contains(&f.inside.ms), "{}", f.inside.ms);
    let is = |w: What| f.inside.streams.iter().find(|s| s.what == w).unwrap_or_else(|| panic!("{:?}", f.inside));
    assert_eq!((is(What::Video).wide, is(What::Video).high, is(What::Audio).codec.as_str()), (640, 360, "aac"));
    assert!(is(What::Audio).language.starts_with("fr") && is(What::Subtitle).language.starts_with("en"), "{:?}", f.inside.streams);
    assert_eq!(f.marks.iter().map(|m| (m.what.as_str(), m.from, m.to)).collect::<Vec<_>>(), [("intro", 0, 2000)]);
    assert_eq!(file("Log").label, "HD");
    let t = file("Tide");
    assert!(!t.broken.is_empty() && t.inside.ms == 0);
    l.stop();
}

#[test]
fn real_songs() {
    if !["ffmpeg", "ffprobe"].iter().all(|p| Command::new(p).arg("-version").output().is_ok()) {
        eprintln!("There is no ffmpeg here: nothing was tested.");
        return;
    }
    let d = Dir::new();
    let kinds = [
        ("a.mp3", "libmp3lame", "mp3", "mp3"),
        ("b.flac", "flac", "flac", "flac"),
        ("c.ogg", "libvorbis", "ogg", "vorbis"),
        ("d.opus", "libopus", "ogg", "opus"),
        ("e.m4a", "aac", "mp4", "aac"),
        ("f.m4a", "alac", "mp4", "alac"),
        ("g.wma", "wmav2", "asf", "wmav2"),
        ("h.wav", "pcm_s16le", "wav", "pcm_s16le"),
    ];
    for (n, (name, codec, ..)) in kinds.iter().enumerate() {
        let track = format!("track={}/8", n + 1);
        let title = format!("title=Song {name}");
        let mut args = vec!["-f", "lavfi", "-i", "sine=d=2:r=48000", "-ac", "2", "-c:a", codec, "-metadata", &track, "-metadata", &title];
        for m in [
            "artist=Ada Example",
            "album=Songs of the Pier",
            "album_artist=Ada Example",
            "date=1999",
            "genre=Folk",
            "disc=1/1",
            "lyrics=Fog",
            "REPLAYGAIN_TRACK_GAIN=-7.50 dB",
            "R128_TRACK_GAIN=-3200",
        ] {
            args.extend(["-metadata", m]);
        }
        make(&d.films().join("Pier").join(name), &args);
    }
    let o = Open { dir: d.0.join("data/library"), films: vec![d.films()], outside: "http://127.0.0.1:9".into(), told: Box::new(|_| ()) };
    let l = Library::open(o).unwrap();
    l.change_folder("films", None, None, Some(FolderKind::Music)).unwrap();
    l.begin();
    until("the songs", || l.counts().songs == 8 && l.shelf().items.iter().filter(|i| i.sort == Sort::Song).all(|i| i.more.is_some()));
    let s = l.shelf();
    for (n, (name, _, container, codec)) in kinds.iter().enumerate() {
        let i = s.items.iter().find(|i| i.files.first().is_some_and(|f| f.way.ends_with(name))).unwrap();
        let (f, more, x) = (&i.facts, i.more.as_ref().unwrap(), &i.files[0].inside);
        println!("{name}: {:?} {:?} {:?} {more:?} {x:?}", i.name(), f.season, f.number);
        assert_eq!((x.container.as_str(), x.streams[0].codec.as_str(), x.streams[0].channels, x.streams[0].rate), (*container, *codec, 2, 48000), "{name}");
        assert!((1900..2200).contains(&x.ms), "{name} {}", x.ms);
        // WAV has no place for a number or an album artist.
        assert_eq!((i.name(), more.artists[0].name.as_str(), f.year), (format!("Song {name}").as_str(), "Ada Example", Some(1999)), "{name}");
        if *container != "wav" {
            assert_eq!((f.season, f.number, f.genres.as_slice()), (Some(1), Some(n as i32 + 1), &["Folk".to_string()][..]), "{name}");
        }
        if ["mp3", "flac", "vorbis"].contains(codec) {
            assert_eq!(more.gain, Some(-7.5), "{name}");
        }
        if *codec == "opus" {
            assert_eq!(more.gain, Some(-7.5), "{name}");
        }
    }
    assert_eq!(l.counts().albums, 1, "{:?}", s.items.iter().map(|i| (i.sort, i.name(), &i.parent)).collect::<Vec<_>>());
    l.stop();
}
