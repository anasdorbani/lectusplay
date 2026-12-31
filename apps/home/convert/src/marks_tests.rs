use super::*;
use crate::tests::{Dir, dir, ff, tools};
use std::fs;

/// Tunes that nobody ever wrote: the same number is always the same tune.
fn tune(seed: u64, seconds: u32, loud: f32, o: &mut Vec<i16>) {
    let mut r = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = || {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        (r >> 40) as f32 / (1 << 24) as f32
    };
    let mut left = seconds as usize * 8000;
    while left > 0 {
        let long = ((0.1 + next() * 0.4) * 8000.) as usize;
        let (a, b, hiss) = (120. * 14f32.powf(next()), 120. * 14f32.powf(next()), next() * 0.1);
        for n in 0..long.min(left) {
            let t = n as f32 / 8000. * 2. * std::f32::consts::PI;
            let fade = 1. - n as f32 / long as f32 * 0.7;
            o.push((((t * a).sin() * 0.4 + (t * b).sin() * 0.3 + (next() - 0.5) * hiss) * fade * loud * 32000.) as i16);
        }
        left -= long.min(left);
    }
}

/// An episode of tunes: which, how many seconds, how loud. Each is packed in another way.
pub(crate) fn episode(d: &Dir, n: usize, l: &[(u64, u32, f32)], more: &str) -> (PathBuf, Inside) {
    let mut s = Vec::new();
    l.iter().for_each(|(seed, seconds, loud)| tune(*seed, *seconds, *loud, &mut s));
    let raw = d.0.join(format!("{n}.raw"));
    fs::write(&raw, s.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    let how = ["-c:a aac -b:a 96k", "-c:a ac3 -b:a 192k -ar 48000 -ac 6", "-c:a libmp3lame -b:a 128k -ar 44100", "-c:a flac"][n % 4];
    let to = d.0.join(format!("{n}.mkv"));
    ff(&format!("-f s16le -ar 8000 -ac 1 -i {} {more} {how} {}", raw.display(), to.display()));
    fs::remove_file(raw).unwrap();
    let i = probe(&tools(), &to).unwrap();
    (to, i)
}
fn marks(l: &[(PathBuf, Inside)]) -> Vec<Vec<Found>> {
    find_marks(&tools(), l, &|| false).into_iter().map(Result::unwrap).collect()
}
fn about(m: &[Found], kind: &str, from: u64, to: u64) {
    let l: Vec<&Found> = m.iter().filter(|m| m.kind == kind).collect();
    assert_eq!(l.len(), 1, "{kind}: {m:?}");
    assert!(l[0].from.abs_diff(from * 1000) < 700 && l[0].to.abs_diff(to * 1000) < 700, "{from} to {to}: {l:?}");
}

#[test]
fn the_same_intro_at_other_places() {
    let d = dir("intro");
    // The third begins with a long scene, the fourth has none, all end with the same tune; in the second something comes behind it.
    let l = [
        episode(&d, 0, &[(1, 30, 1.), (100, 40, 0.8), (2, 230, 1.), (200, 60, 0.7)], ""),
        episode(&d, 1, &[(3, 12, 1.), (100, 40, 0.3), (4, 240, 1.), (200, 60, 0.7), (5, 28, 0.9)], ""),
        episode(&d, 2, &[(6, 125, 1.), (100, 40, 0.8), (7, 145, 1.), (200, 60, 0.2)], ""),
        episode(&d, 3, &[(8, 320, 1.), (200, 60, 0.7)], ""),
        episode(&d, 4, &[(100, 40, 0.5), (9, 260, 1.), (200, 60, 0.7)], ""),
    ];
    let o = marks(&l);
    println!("{o:#?}");
    about(&o[0], "intro", 30, 70);
    about(&o[1], "intro", 12, 52);
    about(&o[2], "intro", 125, 165);
    about(&o[4], "intro", 0, 40);
    assert!(o[3].iter().all(|m| m.kind != "intro"));
    about(&o[0], "credits", 300, 360);
    about(&o[1], "credits", 292, 352);
    about(&o[2], "credits", 310, 370);
    about(&o[3], "credits", 320, 380);
}

#[test]
fn two_intros_in_a_season() {
    let d = dir("two");
    let l: Vec<_> = (0..7).map(|n| episode(&d, n, &[(n as u64 + 1, 10 + 9 * n as u32, 1.), (if n < 3 { 100 } else { 101 }, if n < 3 { 30 } else { 45 }, 0.7), (n as u64 + 50, 250, 1.)], "")).collect();
    let o = marks(&l);
    for (n, m) in o.iter().enumerate() {
        let from = 10 + 9 * n as u64;
        about(m, "intro", from, from + if n < 3 { 30 } else { 45 });
        assert_eq!(m.len(), 1);
    }
}

#[test]
fn rather_none() {
    let d = dir("none");
    let t = tools();
    // Nothing in common but the sign of a studio, silence, a hum, and one song in two of them.
    let l: Vec<_> = (0..4)
        .map(|n| {
            let song = if n < 2 { 100 } else { 70 + n as u64 };
            episode(&d, n, &[(99, 8, 1.), (0, 20, 0.), (n as u64 + 1, 40, 1.), (song, 30, 1.), (n as u64 + 20, 200, 1.), (0, 25, 0.)], "")
        })
        .collect();
    assert!(marks(&l).iter().all(Vec::is_empty));
    // One alone, and the same one twice.
    assert_eq!(marks(&l[..1]), [vec![]]);
    assert_eq!(marks(&[l[0].clone(), l[0].clone()]), [vec![], vec![]]);
    assert!(find_marks(&t, &[], &|| false).is_empty());
    // Files that are gone or broken, and a time that is not theirs.
    fs::write(d.0.join("no.mkv"), "no film").unwrap();
    let odd = [(d.0.join("gone.mkv"), l[0].1.clone()), (d.0.join("no.mkv"), Inside::default()), (l[1].0.clone(), Inside { ms: u64::MAX, ..l[1].1.clone() }), l[2].clone()];
    let o = find_marks(&t, &odd, &|| false);
    assert!(o[0].is_err() && o[1] == Ok(vec![]) && o[3] == Ok(vec![]), "{o:?}");
    assert!(find_marks(&t, &l, &|| true).iter().all(|m| m == &Err(STOPPED.into())));
}

#[test]
fn two_episodes_and_chapters() {
    let d = dir("chapters");
    let note = d.0.join("c.txt");
    fs::write(&note, ";FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=20900\ntitle=Chapter 1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=20900\nEND=300000\ntitle=Chapter 2\n").unwrap();
    let more = format!("-i {} -map_metadata 1 -map 0", note.display());
    let mut l = vec![episode(&d, 0, &[(1, 21, 1.), (100, 35, 1.), (2, 250, 1.)], &more), episode(&d, 1, &[(3, 5, 1.), (100, 35, 1.), (4, 260, 1.)], "")];
    let o = marks(&l);
    // The chapter says it better.
    assert_eq!(o[0].iter().map(|m| (m.kind.as_str(), m.from)).collect::<Vec<_>>(), [("intro", 20_900)]);
    about(&o[1], "intro", 5, 40);
    // A name counts before all.
    l[1].1.chapters =
        vec![Chapter { ms: 0, name: "Recap".into() }, Chapter { ms: 7000, name: " Opening 1".into() }, Chapter { ms: 41_000, name: "Part A".into() }, Chapter { ms: 280_000, name: "Credits".into() }];
    let o = marks(&l);
    assert_eq!(o[1].iter().map(|m| (m.kind.as_str(), m.from, m.to, m.sure)).collect::<Vec<_>>(), [("recap", 0, 7000, 1.), ("intro", 7000, 41_000, 1.), ("credits", 280_000, l[1].1.ms, 1.)]);
}

#[test]
fn words_on_black() {
    let d = dir("black");
    let t = tools();
    let words: String = (1..200).map(|n| format!("The {n}th person who carried something     Somebody Number {n}\\N")).collect();
    // The credits roll from 200 to 270; then a scene; then more to 330. Before that a night with some lamps.
    let ass = format!(
        "[Script Info]\nPlayResX: 640\nPlayResY: 360\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, Bold, Alignment, MarginL, MarginR, MarginV\nStyle: A,DejaVu Sans,14,&H00FFFFFF,0,8,10,10,0\n\n[Events]\nFormat: Layer, Start, End, Style, Text\nDialogue: 0,0:03:20.00,0:04:30.00,A,{{\\move(320,20,320,-1200)}}{words}\nDialogue: 0,0:05:00.00,0:05:30.00,A,{{\\move(320,20,320,-600)}}{words}\n"
    );
    fs::write(d.0.join("w.ass"), ass).unwrap();
    let to = d.0.join("a.mkv");
    ff(&format!(
        "-f lavfi -i testsrc2=s=640x360:r=25:d=330 -vf 'drawbox=c=black:t=fill:enable=between(t\\,197\\,270)+gte(t\\,300),drawbox=c=0x101418:t=fill:enable=between(t\\,140\\,197),noise=alls=12:allf=t:enable=between(t\\,140\\,197),drawbox=x=100:y=50:w=6:h=6:c=white:t=fill:enable=between(t\\,140\\,197),subtitles={}/w.ass' -c:v libx264 -preset ultrafast -crf 28 -g 100 {}",
        d.0.display(),
        to.display()
    ));
    let i = probe(&t, &to).unwrap();
    let o = marks(&[(to, i)]);
    println!("{o:?}");
    let o: Vec<_> = o[0].iter().map(|m| (m.kind.as_str(), m.from.div_ceil(1000), m.to.div_ceil(1000))).collect();
    assert!(o.len() == 2 && o[0].0 == "credits" && o[0].1.abs_diff(200) <= 1 && o[0].2.abs_diff(270) <= 1 && o[1].1.abs_diff(300) <= 1 && o[1].2 == 330, "{o:?}");
}
