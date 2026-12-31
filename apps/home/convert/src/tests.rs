//! With real films, made by ffmpeg into a folder of their own. On a computer with a graphics chip they use it, too.

use crate::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) struct Dir(pub PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(crate) fn dir(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("convert-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    Dir(d)
}
pub(crate) fn ff(args: &str) {
    let o = Command::new("ffmpeg").args(["-nostdin", "-v", "error", "-y"]).args(split(args)).output().unwrap();
    assert!(o.status.success(), "{args}\n{}", String::from_utf8_lossy(&o.stderr));
}
/// By spaces, but not inside of '...'.
fn split(s: &str) -> Vec<String> {
    s.split('\'').enumerate().flat_map(|(n, x)| if n % 2 == 1 { vec![x.to_string()] } else { x.split_whitespace().map(str::to_string).collect() }).collect()
}
fn lines(program: &str, args: &str) -> Vec<String> {
    let o = Command::new(program).args(split(args)).output().unwrap();
    String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect()
}
pub(crate) fn tools() -> Tools {
    find_tools(Path::new("/nowhere")).unwrap()
}
/// 24000/1001 pictures a second, sound a little earlier than the picture, two sounds, subtitles.
fn film(d: &Dir, name: &str, seconds: u32, more: &str) -> PathBuf {
    let to = d.0.join(name);
    fs::write(d.0.join("s.srt"), "1\n00:00:01,000 --> 00:00:04,000\nFirst <i>words</i>\n\n2\n00:00:10,000 --> 00:00:14,000\nSecond words\n").unwrap();
    ff(&format!(
        "-f lavfi -i testsrc2=s=640x360:r=24000/1001:d={seconds} -f lavfi -i sine=f=440:r=48000:d={seconds} -i {}/s.srt -filter_complex '[1:a]asplit=2[a][b]' -map 0:v -map [a] -map [b] -map 2 -c:v libx264 -preset ultrafast -bf 2 -c:a:0 ac3 -c:a:1 aac -metadata:s:a:1 language=fre {more} {}",
        d.0.display(),
        to.display()
    ));
    to
}
fn converter(d: &Dir, s: Settings) -> Arc<Converter> {
    Converter::open(d.0.join("work"), d.0.join("tools"), s)
}
fn off() -> Settings {
    Settings { hardware: Hardware::Off, software_threads: 4, ..Settings::default() }
}

/// All pieces as one file, asked for in this order.
fn together(s: &Arc<Session>, order: &[u32], to: &Path) {
    let mut l = vec![vec![]; order.len()];
    for n in order {
        l[*n as usize] = fs::read(s.piece(*n).unwrap_or_else(|e| panic!("{n}: {e}"))).unwrap();
    }
    let mut b = s.first().map(|p| fs::read(p).unwrap()).unwrap_or_default();
    l.iter().for_each(|x| b.extend(x));
    fs::write(to, b).unwrap();
}
/// Wild, but every piece once.
fn wild(n: u32) -> Vec<u32> {
    let mut l: Vec<u32> = (0..n).collect();
    let mut x = 11u32;
    for k in (1..l.len()).rev() {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
        l.swap(k, (x >> 16) as usize % (k + 1));
    }
    l
}
/// When each picture is seen, in milliseconds, in order.
fn times(p: &Path, stream: &str) -> Vec<f64> {
    let mut l: Vec<f64> = lines("ffprobe", &format!("-v error -select_streams {stream} -show_entries packet=pts_time -of csv=p=0 {}", p.display()))
        .iter()
        .filter_map(|l| l.trim_end_matches(',').parse::<f64>().ok())
        .map(|x| x * 1000.)
        .collect();
    l.sort_by(f64::total_cmp);
    l
}
/// The largest break in a tone of 440 Hz: 0 is a clean one.
fn clicks(p: &Path) -> f64 {
    let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(p).args(["-map", "0:a:0", "-ac", "1", "-ar", "48000", "-f", "f32le", "-"]).output().unwrap();
    let l: Vec<f64> = o.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) as f64).collect();
    let l = &l[4800..l.len() - 4800];
    let top = l.iter().fold(0f64, |a, x| a.max(x.abs()));
    let k = 2. * (std::f64::consts::TAU * 440. / 48000.).cos();
    l.windows(3).map(|w| (w[0] + w[2] - k * w[1]).abs()).fold(0., f64::max) / top
}

fn same_times(a: &[f64], b: &[f64], within: f64) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() <= within, "{x} {y}");
    }
}
/// Every block of sound follows the one before.
fn no_holes(p: &Path, long: f64) {
    let l = times(p, "a:0");
    for w in l.windows(2) {
        assert!((w[1] - w[0] - long).abs() < 1.1, "{} {}", w[0], w[1]);
    }
}

#[test]
fn converted_pieces_fit() {
    let d = dir("converted");
    let f = film(&d, "a.mkv", 31, "-g 100");
    let i = probe(&tools(), &f).unwrap();
    assert_eq!((i.container.as_str(), i.streams.len(), i.streams[1].channels, i.streams[2].language.as_str()), ("matroska", 4, 1, "fre"));
    // ffmpeg alone says nearly the same.
    let j = probe(&Tools { ffprobe: None, ..tools() }, &f).unwrap();
    assert_eq!(
        (&j.container, j.streams.len(), j.streams[2].language.as_str(), j.picture().map(|p| (p.wide, p.high, p.bits, p.codec.clone()))),
        (&i.container, 4, "fre", i.picture().map(|p| (p.wide, p.high, p.bits, p.codec.clone())))
    );
    assert!(j.ms.abs_diff(i.ms) <= 10);
    let can = Can { video: vec![Video { codec: "h264".into(), high: 240, ..Video::default() }], ..Can::browser(false) };
    let plan = decide(&i, &can, &Want::default(), &off());
    assert_eq!(plan.how, How::Converted);
    for kind in [Kind::Fmp4, Kind::Ts] {
        let c = converter(&d, off());
        let plan = Plan { kind, ..plan.clone() };
        let s = c.session("k", &f, &i, &plan, &Want::default()).unwrap();
        let n = s.playlist().matches("#EXTINF").count() as u32;
        assert_eq!(n, 11);
        let sum: f64 = s.playlist().lines().filter_map(|l| l.strip_prefix("#EXTINF:")?.trim_end_matches(',').parse::<f64>().ok()).sum();
        assert!((sum * 1000. - i.ms as f64).abs() < 1.);
        let (a, b) = (d.0.join("straight.mp4"), d.0.join("wild.mp4"));
        together(&s, &(0..n).collect::<Vec<_>>(), &a);
        c.stop("k");
        let s = c.session("k", &f, &i, &plan, &Want::default()).unwrap();
        together(&s, &wild(n), &b);
        // The first time in the file is that of the sound, which the pieces count from.
        let begin = lines("ffprobe", &format!("-v error -show_entries format=start_time -of csv=p=0 {}", f.display()))[0].parse::<f64>().unwrap() * 1000.;
        let front = if kind == Kind::Ts { 10_000. } else { 100. };
        let source: Vec<f64> = times(&f, "v:0").iter().map(|t| t - begin + front).collect();
        for p in [&a, &b] {
            same_times(&times(p, "v:0"), &source, 1.);
            no_holes(p, 1024. / 48.);
        }
        same_times(&times(&a, "a:0"), &times(&b, "a:0"), 0.1);
        let (x, y) = (clicks(&a), clicks(&b));
        println!("{kind:?}: breaks in the tone, straight {x:.5}, wild {y:.5}");
        assert!(y < 0.02 && x < 0.02, "{x} {y}");
        // Nothing is seen twice, and every picture can be decoded.
        let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&b).args(["-fps_mode", "passthrough", "-enc_time_base", "1:90000", "-f", "null", "-"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stderr), "");
    }
}

#[test]
fn packed_pieces_are_the_film_itself() {
    let d = dir("packed");
    let crc = |p: &Path| -> Vec<String> {
        lines("ffmpeg", &format!("-v error -i {} -map 0:v -c copy -copyts -f framecrc -", p.display()))
            .iter()
            .filter(|l| !l.starts_with('#'))
            .map(|l| l.split(',').skip(4).take(2).collect::<String>())
            .collect()
    };
    // Closed and open groups of pictures, and the index of both kinds of file.
    for (name, more) in [("a.mkv", "-g 60"), ("b.mp4", "-g 60 -c:s mov_text -movflags +faststart"), ("c.mkv", "-x264-params keyint=50:open-gop=1:bframes=3")] {
        let f = film(&d, name, 40, more);
        let i = probe(&tools(), &f).unwrap();
        let can = Can { files: vec![], hls: vec![Hls { kind: Kind::Fmp4, video: vec!["h264".into()], sound: vec!["aac".into()] }], ..Can::browser(false) };
        for sound in [1, 2] {
            let want = Want { sound: Some(sound), ..Want::default() };
            let plan = decide(&i, &can, &want, &off());
            assert_eq!((plan.how, matches!(plan.sound, SoundDo::Copy { .. })), (How::Packed, sound == 2));
            let c = converter(&d, off());
            let s = c.session("k", &f, &i, &plan, &want).unwrap();
            assert_eq!(s.plan().how, How::Packed);
            let n = s.playlist().matches("#EXTINF").count() as u32;
            assert!(n >= 6, "{n}");
            let b = d.0.join("wild.mp4");
            together(&s, &wild(n), &b);
            assert_eq!(crc(&f), crc(&b), "{name}");
            // The picture stands to the sound as before.
            let begin = lines("ffprobe", &format!("-v error -show_entries format=start_time -of csv=p=0 {}", f.display()))[0].parse::<f64>().unwrap() * 1000.;
            same_times(&times(&b, "v:0"), &times(&f, "v:0").iter().map(|t| t - begin + 200.).collect::<Vec<_>>(), 1.1);
            no_holes(&b, 1024. / 48.);
            let x = clicks(&b);
            println!("{name} sound {sound}: {n} pieces, breaks in the tone {x:.5}");
            assert!(x < 0.02, "{x}");
        }
    }
}

#[test]
fn a_file_without_an_index() {
    let d = dir("ts");
    let f = d.0.join("a.ts");
    ff(&format!("-f lavfi -i testsrc2=s=640x360:r=25:d=30 -f lavfi -i sine=f=440:r=48000:d=30 -c:v libx264 -preset ultrafast -g 25 -bf 2 -c:a mp2 -output_ts_offset 5000 {}", f.display()));
    let i = probe(&tools(), &f).unwrap();
    assert_eq!(i.container, "mpegts");
    let c = converter(&d, off());
    let plan = decide(&i, &Can::browser(false), &Want::default(), &off());
    assert_eq!((plan.how, plan.why.contains(&"ContainerNotSupported")), (How::Packed, true));
    let s = c.session("k", &f, &i, &plan, &Want::default()).unwrap();
    let n = s.playlist().matches("#EXTINF").count() as u32;
    let b = d.0.join("wild.mp4");
    together(&s, &wild(n), &b);
    assert_eq!(times(&b, "v:0").len(), 750);
    no_holes(&b, 1024. / 48.);
    assert!(clicks(&b) < 0.02);
}

#[test]
fn sound_alone() {
    let d = dir("sound");
    let f = d.0.join("a.flac");
    ff(&format!("-f lavfi -i sine=f=440:r=48000:d=40 {}", f.display()));
    let i = probe(&tools(), &f).unwrap();
    let can = Can::browser(false);
    assert_eq!(decide(&i, &can, &Want::default(), &off()).how, How::AsItIs);
    let can = Can { files: vec![], hls: vec![Hls { kind: Kind::Fmp4, video: vec![], sound: vec!["aac".into()] }], ..can };
    let c = converter(&d, off());
    let s = c.session("k", &f, &i, &decide(&i, &can, &Want::default(), &off()), &Want::default()).unwrap();
    let n = s.playlist().matches("#EXTINF").count() as u32;
    assert_eq!(n, 7);
    let b = d.0.join("wild.mp4");
    together(&s, &wild(n), &b);
    no_holes(&b, 1024. / 48.);
    let l = times(&b, "a:0");
    assert!((l[0] - 100.).abs() < 1. && l[l.len() - 1] > 39_900. && clicks(&b) < 0.02);
}

fn running(d: &Dir) -> usize {
    let own = d.0.to_string_lossy().into_owned();
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|p| fs::read(p.path().join("cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).contains(&own) && c.windows(6).any(|w| w == b"ffmpeg")))
        .count()
}
fn until(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn it_waits_sleeps_and_ends() {
    let d = dir("ends");
    let f = film(&d, "a.mkv", 200, "-g 100");
    let i = probe(&tools(), &f).unwrap();
    let can = Can { video: vec![Video { codec: "h264".into(), high: 120, ..Video::default() }], ..Can::browser(false) };
    let plan = decide(&i, &can, &Want::default(), &off());
    let c = Converter::open_with(d.0.join("work"), d.0.join("tools"), Settings { most_at_once: 1, ..off() }, Duration::from_secs(3));
    let s = c.session("a", &f, &i, &plan, &Want::default()).unwrap();
    s.piece(0).unwrap();
    // It stops about a minute ahead, long before the end.
    let count = || fs::read_dir(d.0.join("work/0")).map_or(0, |l| l.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "m4s")).count());
    until("ahead", || {
        s.touch();
        count() >= 20
    });
    std::thread::sleep(Duration::from_millis(700));
    s.touch();
    assert!((20..=23).contains(&count()), "{}", count());
    assert_eq!((running(&d), c.all().len()), (1, 1));
    // The same one again is no second film.
    assert!(Arc::ptr_eq(&s, &c.session("a", &f, &i, &plan, &Want::default()).unwrap()));
    // What was seen goes.
    s.piece(40).unwrap();
    s.piece(41).unwrap();
    until("tidy", || !d.0.join("work/0/0.m4s").exists());
    // Nobody asks: all of it ends, and wakes up again.
    until("sleep", || running(&d) == 0 && !d.0.join("work/0").exists());
    assert!(c.all().is_empty());
    assert!(s.piece(42).unwrap().is_file() && s.first().unwrap().is_file());
    // Two that look at different places do not fight for ever.
    let t = s.clone();
    let other = std::thread::spawn(move || t.piece(5).is_ok());
    let _ = s.piece(60);
    let _ = other.join().unwrap();
    drop(s);
    drop(c);
    until("end", || running(&d) == 0);
}

/// Hung up without a word: the next film does not wait for long, and never takes the place of one that is watched.
#[test]
fn whoever_is_gone_gives_way() {
    let d = dir("gone");
    let f = film(&d, "a.mkv", 200, "-g 100");
    let i = probe(&tools(), &f).unwrap();
    let can = Can { video: vec![Video { codec: "h264".into(), high: 120, ..Video::default() }], ..Can::browser(false) };
    let plan = decide(&i, &can, &Want::default(), &off());
    let c = converter(&d, Settings { most_at_once: 1, ..off() });
    let begin = |k: &str| c.session(k, &f, &i, &plan, &Want::default());
    let going = || c.all().into_iter().map(|g| g.key).collect::<Vec<_>>();
    // The same device with another film.
    let a = begin("tv/a").unwrap();
    a.piece(0).unwrap();
    let at = Instant::now();
    let b = begin("tv/b").unwrap();
    assert!(at.elapsed() < Duration::from_secs(1));
    b.piece(0).unwrap();
    assert_eq!(going(), ["tv/b"]);
    // The first one does not push it away, as it was asked just now.
    assert!(a.piece(1).unwrap_err().contains("already converting"));
    // Another device: refused as soon as it is clear that somebody watches.
    let on = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (go, watched) = (on.clone(), b.clone());
    let t = std::thread::spawn(move || {
        while go.load(std::sync::atomic::Ordering::SeqCst) {
            watched.touch();
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    let at = Instant::now();
    assert!(begin("phone/c").err().unwrap().contains("already converting"));
    assert!(at.elapsed() < Duration::from_secs(5));
    on.store(false, std::sync::atomic::Ordering::SeqCst);
    t.join().unwrap();
    // The reader hung up: a few seconds, and the next one begins.
    b.left();
    let at = Instant::now();
    begin("phone/c").unwrap().piece(0).unwrap();
    assert!(at.elapsed() < Duration::from_secs(12), "{:?}", at.elapsed());
    assert_eq!(going(), ["phone/c"]);
}

#[test]
fn a_broken_or_missing_film_is_an_error() {
    let d = dir("broken");
    let f = d.0.join("a.mkv");
    fs::write(&f, [&[0x1a, 0x45, 0xdf, 0xa3][..], &[0x55; 5000]].concat()).unwrap();
    assert!(probe(&tools(), &f).is_err() && probe(&tools(), Path::new("/nowhere/a.mkv")).is_err());
    // A list of other files is no film.
    fs::write(d.0.join("list.mp4"), format!("#EXTM3U\n#EXTINF:10,\n{}\n#EXT-X-ENDLIST\n", f.display())).unwrap();
    fs::write(d.0.join("cat.mp4"), format!("ffconcat version 1.0\nfile {}\n", f.display())).unwrap();
    assert!(probe(&tools(), &d.0.join("list.mp4")).is_err() && probe(&tools(), &d.0.join("cat.mp4")).is_err());
    // Half a film: what is there plays, the rest is empty, and it ends.
    let whole = film(&d, "whole.mkv", 30, "-g 60");
    let i = probe(&tools(), &whole).unwrap();
    let b = fs::read(&whole).unwrap();
    fs::write(&f, &b[..b.len() / 2]).unwrap();
    let can = Can { video: vec![Video { codec: "h264".into(), high: 120, ..Video::default() }], ..Can::browser(false) };
    let c = converter(&d, Settings { most_at_once: 3, ..off() });
    let s = c.session("a", &f, &i, &decide(&i, &can, &Want::default(), &off()), &Want::default()).unwrap();
    assert!(s.piece(0).is_ok());
    let _ = s.piece(9);
    fs::write(&f, "nothing").unwrap();
    let s = c.session("b", &f, &i, &decide(&i, &can, &Want::default(), &off()), &Want::default()).unwrap();
    let e = s.piece(0).unwrap_err();
    assert!(e.ends_with('.') && !e.contains("0x"), "{e}");
}

/// Only says something on a computer with a chip: the image that builds this has none, and there the report has to say so.
#[test]
fn the_chip_or_a_word_about_it() {
    let d = dir("chip");
    let c = converter(&d, Settings::default());
    assert!(c.report().is_none());
    let r = c.test();
    println!("{} with {}: {:?}", r.version, r.hardware, r.words);
    r.ways.iter().for_each(|w| println!("  {} {} {} {}", w.what, w.with, w.works, w.words));
    assert_eq!(r.words.is_empty(), r.hardware != "software");
    assert_eq!(c.report(), Some(r.clone()));
    drop(c);
    // It is still known at the next start, and not with other settings.
    let c = converter(&d, Settings::default());
    assert_eq!(c.report(), Some(r.clone()));
    c.set_settings(off());
    assert!(c.report().is_none() && c.test().words.is_empty());
    if r.hardware == "software" {
        return;
    }
    // Films with everything that is difficult, on each chip: they all come out right, by whichever way.
    let l = "-f lavfi -i sine=f=440:r=48000:d=7";
    let make = |name: &str, args: &str| {
        let f = d.0.join(name);
        ff(&format!("{args} {}", f.display()));
        f
    };
    let films = [
        make("sd.mkv", &format!("-f lavfi -i testsrc2=s=720x576:r=25:d=7 {l} -vf setsar=16/15,setfield=tff -flags +ilme+ildct -c:v mpeg2video -c:a ac3")),
        make("odd.mkv", &format!("-f lavfi -i testsrc2=s=1279x533:r=30:d=7 {l} -pix_fmt yuv444p -c:v libx264 -preset ultrafast -c:a flac")),
        make("vp9.webm", &format!("-f lavfi -i testsrc2=s=1280x720:r=60:d=7 {l} -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -c:a libopus")),
        make(
            "hlg.mkv",
            &format!(
                "-f lavfi -i testsrc2=s=1920x1080:r=25:d=7 {l} -pix_fmt yuv420p10le -c:v libx265 -preset ultrafast -x265-params log-level=error -color_primaries bt2020 -color_trc arib-std-b67 -colorspace bt2020nc -c:a ac3"
            ),
        ),
    ];
    for hardware in [Hardware::Qsv, Hardware::Vaapi, Hardware::Off] {
        let c = converter(&d, Settings { hardware, ..Settings::default() });
        for f in &films {
            let i = probe(&tools(), f).unwrap();
            let can = Can {
                files: vec![],
                hls: vec![Hls { kind: Kind::Fmp4, video: vec!["h264".into()], sound: vec!["aac".into()] }],
                video: vec![Video { codec: "h264".into(), bits: 8, high: 480, ranges: vec![Range::Sdr], ..Video::default() }],
                ..Can::default()
            };
            let s = c.session("k", f, &i, &decide(&i, &can, &Want::default(), &c.settings()), &Want::default()).unwrap();
            let b = d.0.join("out.mp4");
            together(&s, &[2, 0, 1], &b);
            let begin = lines("ffprobe", &format!("-v error -show_entries format=start_time -of csv=p=0 {}", f.display()))[0].parse::<f64>().unwrap() * 1000.;
            let (made, mut source) = (times(&b, "v:0"), times(f, "v:0").iter().map(|t| t - begin + 100.).collect::<Vec<_>>());
            // Chips keep the very first picture of half lines for themselves: they need one before it.
            if i.picture().unwrap().interlaced && made.len() + 1 == source.len() {
                source.remove(0);
            }
            same_times(&made, &source, 1.1);
            let o = probe(&tools(), &b).unwrap();
            let p = o.picture().unwrap();
            println!("{:?} {}: {} {}x{} {} {:?}", hardware, f.file_name().unwrap().display(), c.all()[0].hardware, p.wide, p.high, p.points, p.range);
            assert!(p.range == Range::Sdr && p.bits == 8 && !p.interlaced && p.shape == 1.);
        }
    }
}

fn mean(p: &Path, at: &str, area: &str) -> [f64; 3] {
    let o = Command::new("ffmpeg")
        .args(["-v", "error", "-ss", at, "-i"])
        .arg(p)
        .args(["-frames:v", "1", "-vf", &format!("{area},scale=1:1:flags=area,format=rgb24"), "-f", "rawvideo", "-"])
        .output()
        .unwrap();
    let b = o.stdout;
    assert_eq!(b.len(), 3, "{}", String::from_utf8_lossy(&o.stderr));
    [b[0] as f64, b[1] as f64, b[2] as f64]
}

#[test]
fn words_in_the_picture_and_beside() {
    let d = dir("words");
    fs::write(d.0.join("s.srt"), "1\n00:00:04,000 --> 00:00:08,000\nWORDS WORDS WORDS\nWORDS WORDS WORDS\n").unwrap();
    let f = d.0.join("a.mkv");
    ff(&format!("-f lavfi -i color=c=black:s=640x360:r=25:d=12 -i {}/s.srt -map 0 -map 1 -map 1 -c:v libx264 -preset ultrafast -c:s:0 ass -c:s:1 srt {}", d.0.display(), f.display()));
    let i = probe(&tools(), &f).unwrap();
    let c = converter(&d, off());
    let can = Can::browser(false);
    // Styled ones are drawn for a browser, plain ones are given to it.
    let plan = decide(&i, &can, &Want { subtitle: Some(Sub::Inside(1)), ..Want::default() }, &off());
    assert_eq!((plan.how, &plan.subtitles), (How::Converted, &SubDo::Burn(Sub::Inside(1))));
    let s = c.session("k", &f, &i, &plan, &Want::default()).unwrap();
    let b = d.0.join("out.mp4");
    // The words are there also when it begins in the middle of them.
    together(&s, &[2, 0, 1, 3], &b);
    let bright = |at| mean(&b, at, "crop=iw:ih/3:0:ih*2/3")[0];
    assert!(bright("1") < 3. && bright("5") > 5. && bright("6.5") > 5. && bright("10") < 3., "{} {} {} {}", bright("1"), bright("5"), bright("6.5"), bright("10"));

    let plan = decide(&i, &Can { files: vec![], ..can }, &Want { subtitle: Some(Sub::Inside(2)), ..Want::default() }, &off());
    assert!(plan.how == How::Packed && plan.subtitles == SubDo::Beside(Sub::Inside(2), "webvtt".into()));
    let s = c.session("k", &f, &i, &plan, &Want::default()).unwrap();
    let all: Vec<String> = (0..s.words_list("").matches(".vtt").count() as u32).map(|n| s.words(n).unwrap()).collect();
    assert!(all[0].starts_with("WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:18000,") && all.iter().any(|w| w.contains("00:00:04.000 --> 00:00:08.000\nWORDS")));
    assert!(s.master_with("?t=1").contains("words.m3u8?t=1") && s.master_with("?t=1").contains("\nmain.m3u8?t=1"));
}

#[test]
fn smaller_sizes_when_they_are_asked_for() {
    let d = dir("sizes");
    let f = d.0.join("a.mkv");
    ff(&format!("-f lavfi -i testsrc2=s=1280x720:r=25:d=20 -f lavfi -i sine=f=440:r=48000:d=20 -c:v mpeg4 -q:v 3 -c:a ac3 {}", f.display()));
    let i = probe(&tools(), &f).unwrap();
    let c = converter(&d, off());
    let s = c.session("k", &f, &i, &decide(&i, &Can::browser(false), &Want::default(), &off()), &Want::default()).unwrap();
    let m = s.master();
    assert!(m.contains("\nmain.m3u8") && m.contains("\n1/main.m3u8") && m.contains("\n2/main.m3u8") && m.contains("RESOLUTION=1280x720") && m.contains("RESOLUTION=854x480"), "{m}");
    s.piece(0).unwrap();
    assert_eq!(c.all().len(), 1);
    let one = s.size(1).unwrap();
    assert_eq!(one.playlist(), s.playlist());
    let p = one.piece(1).unwrap();
    assert!(p.is_file() && one.first().unwrap().is_file() && s.size(3).is_none());
    assert_eq!(c.all().len(), 2);
    c.stop("k");
    assert!(c.all().is_empty() && !p.exists() && one.piece(1).is_err());
}

#[test]
fn files_out_of_a_film() {
    let d = dir("files");
    let f = film(&d, "a.mkv", 25, "-g 50");
    let i = probe(&tools(), &f).unwrap();
    let c = converter(&d, off());
    let plan = decide(&i, &Can::browser(false), &Want { high: Some(240), sound: Some(2), ..Want::default() }, &off());
    let to = d.0.join("small.mp4");
    let last = std::cell::Cell::new(0.);
    c.whole(&f, &i, &plan, &to, &|x| last.set(x), &|| false).unwrap();
    let o = probe(&tools(), &to).unwrap();
    assert_eq!((last.get(), o.container.as_str(), o.of(What::Audio).count(), o.of(What::Subtitle).count(), o.picture().unwrap().high), (1., "mp4", 2, 1, 240));
    assert!(o.of(What::Audio).next().unwrap().language == "fre" && o.ms.abs_diff(i.ms) < 150);
    // Its list of places is in front.
    let b = fs::read(&to).unwrap();
    let place = |x: &[u8]| b.windows(4).position(|w| w == x).unwrap();
    assert!(place(b"moov") < place(b"mdat"));
    // Stopped: nothing is left of it.
    let half = d.0.join("half.mp4");
    assert_eq!(c.whole(&f, &i, &plan, &half, &|_| (), &|| true), Err("Stopped.".into()));
    assert!(!half.exists() && fs::read_dir(&d.0).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("half")));

    still(&tools(), &f, 5000, 320, &d.0.join("still.jpg")).unwrap();
    still(&tools(), &f, 5_000_000, 320, &d.0.join("still.jpg")).unwrap();
    assert_eq!(&fs::read(d.0.join("still.jpg")).unwrap()[..2], [0xff, 0xd8]);
    let t = timeline(&tools(), &f, &i, 2000, 160, 3, 3, &d.0.join("tiles"), &|| false).unwrap();
    assert_eq!((t.wide, t.high, t.count, t.sheets), (160, 90, 13, 2));
    assert!(d.0.join("tiles/1.jpg").is_file() && !d.0.join("tiles/2.jpg").exists());
    for (kind, has) in [("srt", "00:00:10,0"), ("vtt", "WEBVTT"), ("ass", "[V4+ Styles]")] {
        let to = d.0.join(format!("w.{kind}"));
        subtitle(&tools(), &f, 3, kind, &to).unwrap();
        assert!(fs::read_to_string(&to).unwrap().contains(has));
    }
    // An old file in Latin letters of one byte.
    fs::write(d.0.join("old.srt"), b"1\n00:00:01,000 --> 00:00:04,000\nD\xe9j\xe0 vu\n").unwrap();
    subtitle(&tools(), &d.0.join("old.srt"), 0, "vtt", &d.0.join("old.vtt")).unwrap();
    assert!(fs::read_to_string(d.0.join("old.vtt")).unwrap().contains("Déjà vu"));
}

/// Subtitles that are pictures, as on a Blu-ray: a white box from 4 to 8 seconds, made for a screen of 1920x1080.
fn pgs() -> Vec<u8> {
    let (w, h) = (400u16, 60u16);
    let mut o = vec![];
    let mut seg = |t: u32, kind: u8, b: &[u8]| {
        o.extend(b"PG");
        o.extend((t * 90_000).to_be_bytes());
        o.extend([0; 4]);
        o.push(kind);
        o.extend((b.len() as u16).to_be_bytes());
        o.extend(b);
    };
    let screen = |n: u8, state: u8, there: bool| {
        let mut b = vec![7, 128, 4, 56, 16, 0, n, state, 0, 0, there as u8];
        if there {
            b.extend([0, 0, 0, 0, 2, 248, 3, 182]);
        }
        b
    };
    let window = [1, 0, 2, 248, 3, 182, (w >> 8) as u8, w as u8, 0, h as u8];
    let row = [0, 0xc0 | (w >> 8) as u8, w as u8, 1, 0, 0].repeat(h as usize);
    let mut object = vec![0, 0, 0, 0xc0];
    object.extend(&(row.len() as u32 + 4).to_be_bytes()[1..]);
    object.extend([(w >> 8) as u8, w as u8, 0, h as u8]);
    object.extend(&row);
    seg(4, 0x16, &screen(0, 0x80, true));
    seg(4, 0x17, &window);
    seg(4, 0x14, &[0, 0, 1, 235, 128, 128, 255]);
    seg(4, 0x15, &object);
    seg(4, 0x80, &[]);
    seg(8, 0x16, &screen(1, 0, false));
    seg(8, 0x17, &window);
    seg(8, 0x80, &[]);
    o
}

#[test]
fn words_that_are_pictures() {
    let d = dir("pgs");
    let sup = d.0.join("a.sup");
    fs::write(&sup, pgs()).unwrap();
    let f = d.0.join("a.mkv");
    // Cut to a wide picture: words that stand below it on the disc have to be seen all the same.
    ff(&format!("-f lavfi -i color=c=black:s=960x400:r=25:d=12 -copyts -i {} -map 0 -map 1 -c:v libx264 -preset ultrafast -c:s copy {}", sup.display(), f.display()));
    let i = probe(&tools(), &f).unwrap();
    for hardware in [Hardware::Auto, Hardware::Off] {
        let c = converter(&d, Settings { hardware, ..Settings::default() });
        for sub in [Sub::Inside(1), Sub::Beside(sup.clone())] {
            let plan = decide(&i, &Can::browser(false), &Want { subtitle: Some(sub.clone()), ..Want::default() }, &Settings::default());
            assert!(plan.subtitles == SubDo::Burn(sub) && plan.why == ["SubtitleCodecNotSupported", "ContainerNotSupported"], "{plan:?}");
            let s = c.session("k", &f, &i, &plan, &Want::default()).unwrap();
            let b = d.0.join("out.mp4");
            together(&s, &[1, 0, 2, 3], &b);
            let bright = |at| mean(&b, at, "crop=iw:ih/3:0:ih*2/3")[0];
            assert!(bright("1") < 3. && bright("5") > 5. && bright("7") > 5. && bright("10") < 3., "{} {} {} {}", bright("1"), bright("5"), bright("7"), bright("10"));
        }
    }
    subtitle(&tools(), &f, 1, "sup", &d.0.join("out.sup")).unwrap();
    assert!(subtitle(&tools(), &f, 1, "srt", &d.0.join("out.srt")).is_err() && !d.0.join("out.srt").exists());
}

/// A weak computer goes on with less care, another chip takes over: the device was told of the first encoder only.
#[test]
fn another_encoder_goes_on() {
    let d = dir("other");
    let f = d.0.join("a.mkv");
    ff(&format!("-f lavfi -i testsrc2=s=640x360:r=25:d=90 -c:v mpeg4 -q:v 5 {}", f.display()));
    let i = probe(&tools(), &f).unwrap();
    let c = converter(&d, off());
    let s = c.session("k", &f, &i, &decide(&i, &Can::browser(false), &Want::default(), &off()), &Want::default()).unwrap();
    let mut b = fs::read(s.piece(0).unwrap()).unwrap();
    b.splice(0..0, fs::read(s.first().unwrap()).unwrap());
    assert!(c.faster() && c.faster() && !c.faster());
    // ffmpeg begins again there, as it waits long before.
    b.extend(fs::read(s.piece(28).unwrap()).unwrap());
    let to = d.0.join("out.mp4");
    fs::write(&to, b).unwrap();
    let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&to).args(["-fps_mode", "passthrough", "-f", "framecrc", "-"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
    assert_eq!(String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.starts_with('#')).count(), 150);
}

#[test]
fn how_it_plays() {
    let v = |codec: &str, high: u32| Stream { index: 0, codec: codec.into(), wide: high * 16 / 9, high, fps: 24., bits: 8, shape: 1., bitrate: 8_000_000, ..Stream::default() };
    let a = |index: u32, codec: &str, channels: u8| Stream { index, what: What::Audio, codec: codec.into(), channels, rate: 48_000, bitrate: 640_000, ..Stream::default() };
    let t = |index: u32, codec: &str| Stream { index, what: What::Subtitle, codec: codec.into(), ..Stream::default() };
    let film = |container: &str, l: Vec<Stream>| Inside { container: container.into(), ms: 7_200_000, bitrate: 9_000_000, streams: l, ..Inside::default() };
    let set = Settings::default();
    let go = |i: &Inside, c: &Can, w: Want| decide(i, c, &w, &set);
    let web = Can::browser(false);
    let hdr = Stream { range: Range::Hdr10, bits: 10, ..v("hevc", 2160) };

    // A player that takes everything gets everything as it is.
    let i = film("matroska", vec![hdr.clone(), a(1, "truehd", 8), t(2, "hdmv_pgs_subtitle")]);
    let p = go(&i, &Can::all(), Want { subtitle: Some(Sub::Inside(2)), ..Want::default() });
    assert!(p.how == How::AsItIs && p.subtitles == SubDo::Inside(2) && p.why.is_empty());
    // Until the line is too slow: then it is smaller, with the sound changed and the words beside it.
    let p = go(&i, &Can::all(), Want { most: Some(4_000_000), subtitle: Some(Sub::Inside(2)), ..Want::default() });
    let VideoDo::To(to) = &p.video else { panic!() };
    assert!(p.how == How::Converted && p.bits <= 4_000_000 && to.high <= 1080 && to.tone_map && p.subtitles == SubDo::Beside(Sub::Inside(2), "hdmv_pgs_subtitle".into()), "{p:?}");

    // Only the file and the sound are in the way.
    let i = film("matroska", vec![v("h264", 1080), a(1, "dts", 6), a(2, "aac", 2)]);
    let p = go(&i, &web, Want::default());
    assert_eq!((p.how, &p.video, p.why.as_slice()), (How::Packed, &VideoDo::Copy, &["ContainerNotSupported", "AudioCodecNotSupported"][..]));
    assert_eq!(p.sound, SoundDo::To { index: 1, codec: "aac".into(), channels: 2, bits: 192_000 });
    // A browser cannot choose the second sound of a file.
    let i = film("mp4", vec![v("h264", 1080), a(1, "aac", 2), a(2, "aac", 2)]);
    assert_eq!(go(&i, &web, Want::default()).how, How::AsItIs);
    let p = go(&i, &web, Want { sound: Some(2), ..Want::default() });
    assert_eq!((p.how, p.sound, p.why.as_slice()), (How::Packed, SoundDo::Copy { index: 2 }, &["SecondaryAudioNotSupported"][..]));

    // HDR stays when the device shows it and HEVC may be made.
    let tv = Can {
        files: vec![File { container: vec!["mp4".into()], ..File::default() }],
        video: vec![Video { codec: "hevc".into(), bits: 10, ranges: vec![Range::Sdr, Range::Hdr10], level: 153, ..Video::default() }],
        hls: vec![Hls { kind: Kind::Fmp4, video: vec!["h264".into(), "hevc".into()], sound: vec!["aac".into(), "ac3".into()] }],
        ..Can::default()
    };
    let i = film("matroska", vec![hdr.clone(), a(1, "dts", 6)]);
    let p = go(&i, &tv, Want::default());
    assert!(p.how == How::Packed && matches!(&p.sound, SoundDo::To { codec, channels: 6, .. } if codec == "ac3"), "{p:?}");
    let p = decide(&i, &tv, &Want { high: Some(1080), ..Want::default() }, &Settings { hevc: true, ..Settings::default() });
    assert!(matches!(&p.video, VideoDo::To(v) if v.ten && !v.tone_map && v.codec == "hevc" && v.high == 1080));
    // Dolby Vision 8 plays as HDR10, 5 has colours that nothing else understands.
    let dolby = |n: u8| film("matroska", vec![Stream { range: Range::Dolby, dolby: n, ..hdr.clone() }]);
    assert_eq!(go(&dolby(8), &tv, Want::default()).how, How::Packed);
    let p = go(&dolby(5), &tv, Want::default());
    assert!(matches!(&p.video, VideoDo::To(v) if v.tone_map) && p.why.contains(&"VideoRangeTypeNotSupported"));

    // Sideways, wide points, odd sizes: always even, never larger than it was.
    let i = film("avi", vec![Stream { turn: 90, ..v("mjpeg", 1081) }]);
    assert!(matches!(&go(&i, &web, Want::default()).video, VideoDo::To(v) if v.wide < v.high && v.wide % 2 == 0 && v.high % 2 == 0));
    let i = film("avi", vec![Stream { wide: 720, shape: 64. / 45., ..v("mpeg4", 576) }]);
    assert!(matches!(&go(&i, &web, Want::default()).video, VideoDo::To(v) if (v.wide, v.high) == (1024, 576)));
    // Whatever stands in a file, there is a plan.
    let i = film("", vec![Stream { wide: 0, high: 0, fps: f32::NAN, shape: f32::NAN, ..v("?", 1) }, a(1, "", 0), t(1, "")]);
    for high in [0, 1, u32::MAX / 16] {
        let _ = go(&i, &web, Want { high: Some(high), most: Some(high as u64), subtitle: Some(Sub::Inside(1)), sound: Some(9), ..Want::default() });
    }
    assert!(p.why.iter().all(|w| plainly(w).ends_with('.')));
}

/// How many samples ffmpeg hears in it, as a player would.
fn samples(p: &Path) -> i64 {
    let o = Command::new("ffmpeg").args(["-nostdin", "-v", "error", "-i"]).arg(p).args(["-map", "0:a", "-ac", "1", "-f", "s16le", "-"]).output().unwrap();
    o.stdout.len() as i64 / 2
}

#[test]
fn songs() {
    let d = dir("songs");
    let f = d.0.join("a.flac");
    ff(&format!("-f lavfi -i sine=f=440:r=44100:d=20.0371 -af volume=-20dB {}", f.display()));
    let i = probe(&tools(), &f).unwrap();
    let c = converter(&d, off());
    let can = Can { hls: vec![Hls { kind: Kind::Fmp4, video: vec![], sound: vec!["aac".into()] }], picks: true, ..Can::default() };
    let plan = decide(&i, &can, &Want::default(), &off());
    let to = d.0.join("a.m4a");
    c.whole(&f, &i, &plan, &to, &|_| (), &|| false).unwrap();
    let o = probe(&tools(), &to).unwrap();
    // It says where the song ends: another block of AAC would be a gap before the next one.
    assert_eq!((o.ms.abs_diff(i.ms) <= 1, o.streams[0].codec.as_str(), o.streams[0].rate), (true, "aac", 44_100));
    assert!((samples(&to) - samples(&f)).abs() <= 1024, "{} {}", samples(&to), samples(&f));
    // From the middle, while it is made.
    let part = d.0.join("part.mp4");
    let mut b = vec![];
    std::io::Read::read_to_end(&mut c.flow(&f, &i, &plan, 15_000).unwrap(), &mut b).unwrap();
    fs::write(&part, &b).unwrap();
    assert!((samples(&part) - 44_100 * 5).abs() < 5000, "{}", samples(&part));
    // Whoever leaves takes ffmpeg along.
    let long = d.0.join("long.flac");
    ff(&format!("-f lavfi -i sine=f=440:r=44100:d=3000 {}", long.display()));
    let mut flow = c.flow(&long, &probe(&tools(), &long).unwrap(), &plan, 1000).unwrap();
    std::io::Read::read_exact(&mut flow, &mut [0; 1000]).unwrap();
    assert_eq!(running(&d), 1);
    drop(flow);
    assert_eq!(running(&d), 0);

    // 10 dB softer is 10 dB more, and silence says nothing.
    let quiet = d.0.join("b.flac");
    ff(&format!("-i {} -af volume=-10dB {}", f.display(), quiet.display()));
    let loud = |p: &Path| loudness(&tools(), p, &probe(&tools(), p).unwrap(), &|| false).unwrap();
    let (a, b) = (loud(&f).unwrap(), loud(&quiet).unwrap());
    assert!((b - a - 10.).abs() < 0.3 && (0. ..40.).contains(&a), "{a} {b}");
    let none = d.0.join("none.wav");
    ff(&format!("-f lavfi -i anullsrc=r=44100:d=3 {}", none.display()));
    assert_eq!(loud(&none), None);
    let l = song::together(&[(1000, a), (1000, a)]).unwrap();
    let mixed = song::together(&[(1000, a), (1000, b)]).unwrap();
    assert!((l - a).abs() < 0.01 && mixed > a && mixed < b && song::together(&[]).is_none());
}

/// A channel is only made anew when its picture has to be, and then all of what comes in can go through what is said here.
#[test]
fn a_channel() {
    let d = dir("channel");
    let f = d.0.join("a.ts");
    ff(&format!("-f lavfi -i testsrc2=s=640x360:r=25:d=6 -f lavfi -i sine=f=440:r=48000:d=6 -c:v libx265 -preset ultrafast -x265-params log-level=error -c:a aac {}", f.display()));
    let c = converter(&d, off());
    let of = |codec: &str| Can { files: vec![], hls: vec![Hls { kind: Kind::Ts, video: vec![codec.into()], sound: vec!["aac".into()] }], ..Can::default() };
    assert!(c.live(&f, &of("hevc")).unwrap().is_none());
    let l = c.live(&f, &of("h264")).unwrap().unwrap();
    let to = d.0.join("b.ts");
    let made = Command::new(&l.program).args(["-v", "error", "-y"]).args(&l.before).arg("-i").arg(&f).args(&l.after).args(["-map", "0:a:0", "-c:a", "copy"]).arg(&to).status().unwrap();
    let i = probe(&tools(), &to).unwrap();
    assert!(made.success() && i.picture().is_some_and(|p| p.codec == "h264" && p.high == 360) && (5500..6800).contains(&i.ms), "{i:?}");
    // It counts as long as somebody holds it.
    let one = converter(&d, Settings { most_at_once: 1, ..off() });
    let first = one.live(&f, &of("h264")).unwrap();
    assert!(one.live(&f, &of("h264")).is_err());
    drop(first);
    assert!(one.live(&f, &of("h264")).unwrap().is_some());
}
