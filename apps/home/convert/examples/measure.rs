//! What this computer can do with a film: `measure test [HARDWARE]`, `measure FILM [HARDWARE] [HEIGHT]`, `measure fetch FOLDER`, `measure marks FILM...`, `measure timeline FILM FOLDER`, `measure whole FILM TO [HARDWARE] [HEIGHT]`.

use lectusplay_convert::*;
use std::path::Path;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |n: usize| a.get(n).map_or("", |s| s.as_str());
    let hardware = |s: &str| serde_json::from_value(serde_json::Value::String(if s.is_empty() { "auto" } else { s }.into())).expect("no such hardware");
    let dir = std::env::temp_dir().join(format!("measure-{}", std::process::id())).join("work");
    let open = |h: &str| Converter::open(dir.clone(), dir.with_file_name("tools"), Settings { hardware: hardware(h), ..Settings::default() });
    let plan_of = |i: &Inside, high: &str| decide(i, &Can::browser(false), &Want { high: Some(high.parse().unwrap_or(1080)), ..Want::default() }, &Settings::default());
    match get(0) {
        "test" => {
            let began = Instant::now();
            println!("{}\n{:.1} s", serde_json::to_string_pretty(&open(get(1)).test()).unwrap(), began.elapsed().as_secs_f32());
        }
        "fetch" => {
            let began = Instant::now();
            println!("{:?} in {:.1} s", fetch_tools(Path::new(get(1)), &|x| eprint!("\r{:.0} %  ", x * 100.), &|| false), began.elapsed().as_secs_f32());
        }
        "timeline" => {
            let (c, f) = (open(""), Path::new(get(1)));
            let t = c.tools().expect("no ffmpeg");
            let i = probe(&t, f).unwrap();
            let began = Instant::now();
            println!("{:?} in {:.1} s", timeline(&t, f, &i, 10_000, 320, 10, 10, Path::new(get(2)), &|| false), began.elapsed().as_secs_f32());
        }
        "whole" => {
            let (c, f) = (open(get(3)), Path::new(get(1)));
            let i = probe(&c.tools().expect("no ffmpeg"), f).unwrap();
            let began = Instant::now();
            let r = c.whole(f, &i, &plan_of(&i, get(4)), Path::new(get(2)), &|x| eprint!("\r{:.0} %  ", x * 100.), &|| false);
            println!("{r:?} in {:.1} s", began.elapsed().as_secs_f32());
        }
        "marks" => {
            let t = open("").tools().expect("no ffmpeg");
            let l: Vec<_> = a[1..].iter().map(|f| (f.into(), probe(&t, Path::new(f)).unwrap())).collect();
            let began = Instant::now();
            for (m, (f, _)) in find_marks(&t, &l, &|| false).iter().zip(&l) {
                println!("{}", Path::new(f).file_name().unwrap_or_default().display());
                m.iter().for_each(|m| println!("  {} {:.1} to {:.1}, sure {:.2}", m.kind, m.from as f32 / 1000., m.to as f32 / 1000., m.sure));
            }
            println!("{:.1} s for each", began.elapsed().as_secs_f32() / l.len().max(1) as f32);
        }
        film => {
            let (c, f) = (open(get(1)), Path::new(film));
            let i = probe(&c.tools().expect("no ffmpeg"), f).unwrap();
            let plan = plan_of(&i, get(2));
            println!("{}", serde_json::to_string(&plan).unwrap());
            let began = Instant::now();
            let s = c.session("k", f, &i, &plan, &Want::default()).unwrap();
            let count = s.playlist().matches("#EXTINF").count() as u32;
            s.piece(0).unwrap();
            println!("first piece after {:.2} s of {count}", began.elapsed().as_secs_f32());
            let jump = Instant::now();
            s.piece(count * 2 / 3).unwrap();
            println!("after a jump {:.2} s", jump.elapsed().as_secs_f32());
            s.piece(0).unwrap();
            for n in 1..count.min(40) {
                s.piece(n).unwrap();
            }
            let g = &c.all()[0];
            println!("speed {:.2}, {:.0} pictures a second, with {}", g.speed, g.fps, g.hardware);
            c.stop("k");
        }
    }
    std::thread::sleep(Duration::from_millis(50));
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}
