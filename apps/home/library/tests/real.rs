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
