//! Photos that the library cannot open itself, such as HEIC, and a picture out of a video, as JPEG: ffmpeg does that. In HEIC a photo is cut into many small pictures.

use crate::convert::Tools;
use crate::pictures::look_at;
use crate::tree::is_video;
use crate::zip::part;
use serde_json::Value;
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(40);
/// Tiles ffmpeg can put together in a reasonable time.
const MOST: u64 = 400;
const LARGEST: u64 = 40 << 20;
/// Large enough for every screen. The whole photo is still the file itself.
const SIDE: usize = 2560;
const SCALE: &str = "scale=w='min(2560,iw)':h='min(2560,ih)':force_original_aspect_ratio=decrease,format=yuvj420p";
const JPEG: [&str; 11] = ["-frames:v", "1", "-an", "-sn", "-c:v", "mjpeg", "-q:v", "3", "-f", "image2pipe", "pipe:1"];

/// Photos, and nothing that could name other files: a list in a file that is called a photo opens none of them.
const FILES: &str = "mov,mp4,m4a,3gp,3g2,mj2,image2,tiff_pipe,bmp_pipe,jpeg_pipe,png_pipe,webp_pipe,gif";
const VIDEOS: &str = "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,avi,mpegts,mpeg,mpegvideo,flv,asf,ogg,rm,dv,mxf";
fn input(p: &Path, kinds: &str) -> [OsString; 6] {
    let mut f = OsString::from("file:");
    f.push(p);
    ["-protocol_whitelist".into(), "file,pipe".into(), "-format_whitelist".into(), kinds.into(), "-i".into(), f]
}

/// A good one of the first pictures of a video: not the very first, which is often black or shakes.
fn frame(t: &Tools, path: &Path) -> Option<Vec<u8>> {
    ["2", "0"].iter().find_map(|from| {
        let mut c = Command::new(&t.ffmpeg);
        c.args(["-v", "error", "-nostdin", "-threads", "2", "-ss", from]).args(input(path, VIDEOS)).args(["-vf", &format!("thumbnail=30,{SCALE}")]).args(JPEG);
        run(&mut c).filter(|b| look_at(b).is_some()).map(plain)
    })
}

pub fn jpeg(t: &Tools, path: &Path) -> Option<Vec<u8>> {
    if is_video(&path.to_string_lossy()) {
        return frame(t, path);
    }
    let size = imagesize::size(path).ok()?;
    let side = size.width.max(size.height).min(SIDE);
    // One of the small pictures is not the photo.
    let whole = |b: &Vec<u8>| look_at(b).is_some_and(|(w, h, _)| w.max(h) as usize * 10 >= side * 9);
    let ffmpeg = |more: &[&str]| {
        let mut c = Command::new(&t.ffmpeg);
        c.args(["-v", "error", "-nostdin", "-threads", "2"]).args(input(path, FILES)).args(more).args(JPEG);
        run(&mut c).filter(whole).map(plain)
    };
    // Since version 8 ffmpeg puts them together by itself.
    ffmpeg(&["-vf", SCALE]).or_else(|| {
        let mut c = Command::new(t.ffprobe.as_ref()?);
        c.args(["-v", "error", "-of", "json", "-show_stream_groups"]).args(input(path, FILES));
        let how = together(&serde_json::from_slice(&run(&mut c)?).ok()?, tilt(path))?;
        ffmpeg(&["-filter_complex", &how, "-map", "[out]"])
    })
}

/// The filter that puts the pieces where they belong.
fn together(v: &Value, tilt: u8) -> Option<String> {
    let groups = v["stream_groups"].as_array()?;
    let grid = groups.iter().flat_map(|g| g["components"].as_array().into_iter().flatten().map(move |c| (g, c))).filter(|(_, c)| c["nb_tiles"].as_u64().is_some_and(|n| (2..=MOST).contains(&n)));
    // Beside one of 200 megapixels there is a smaller one of the same.
    let (group, c) = grid.max_by_key(|(_, c)| c["width"].as_u64())?;
    let n = |v: &Value, k: &str| v[k].as_u64();
    let tiles = c["subcomponents"].as_array().or(c["pieces"].as_array())?;
    let index = n(group, "index")?;
    let from: String = tiles.iter().map(|t| Some(format!("[0:g:{index}:{}]", n(t, "stream_index")?))).collect::<Option<_>>()?;
    let at = tiles.iter().map(|t| Some(format!("{}_{}", n(t, "tile_horizontal_offset")?, n(t, "tile_vertical_offset")?))).collect::<Option<Vec<_>>>()?;
    let turned = ["", "transpose=2,", "hflip,vflip,", "transpose=1,"][tilt as usize % 4];
    Some(format!(
        "{from}xstack=inputs={}:layout={},crop={}:{}:{}:{},{turned}{SCALE}[out]",
        tiles.len(),
        at.join("|"),
        n(c, "width")?,
        n(c, "height")?,
        n(c, "horizontal_offset").unwrap_or(0),
        n(c, "vertical_offset").unwrap_or(0)
    ))
}

/// How often a HEIC has to be turned by a quarter to the left. ffprobe does not say it for one in pieces.
fn tilt(path: &Path) -> u8 {
    meta(path).and_then(|b| b.windows(5).find(|w| w.starts_with(b"irot")).map(|w| w[4] & 3)).unwrap_or(0)
}
/// The box that says what is in the file, which may stand behind the pictures.
fn meta(path: &Path) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    let mut at = 0u64;
    for _ in 0..20 {
        let h = part(&mut f, at, 16)?;
        let (n, name) = (u32::from_be_bytes(h.get(..4)?.try_into().ok()?) as u64, h.get(4..8)?);
        let n = if n == 1 { u64::from_be_bytes(h.get(8..16)?.try_into().ok()?) } else { n };
        if name == b"meta" {
            return part(&mut f, at, if n == 0 { 4 << 20 } else { n.min(4 << 20) });
        }
        at = at.checked_add(n).filter(|_| n >= 8)?;
    }
    None
}

/// Without what the camera wrote: newer versions of ffmpeg copy it, with the place and with a turn that was made already.
fn plain(b: Vec<u8>) -> Vec<u8> {
    let mut out = b.get(..2).unwrap_or_default().to_vec();
    let mut i = 2;
    while let Some(&[0xff, mark, x, y]) = b.get(i..i + 4) {
        let next = i + 2 + ((x as usize) << 8 | y as usize);
        // From here on it is the picture.
        if mark == 0xda || next > b.len() {
            break;
        }
        if mark != 0xe1 {
            out.extend(&b[i..next]);
        }
        i = next;
    }
    out.extend(b.get(i..).unwrap_or_default());
    out
}

/// What a program writes, or nothing when it fails or takes too long.
fn run(c: &mut Command) -> Option<Vec<u8>> {
    let mut p = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let out = p.stdout.take()?;
    let read = std::thread::spawn(move || {
        let mut b = vec![];
        out.take(LARGEST).read_to_end(&mut b).ok().map(|_| b)
    });
    let begun = Instant::now();
    let good = loop {
        match p.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) if begun.elapsed() < LONGEST => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = p.kill();
                let _ = p.wait();
                break false;
            }
        }
    };
    read.join().ok().flatten().filter(|b| good && !b.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_the_camera_is_left() {
        let b = [&b"\xff\xd8\xff\xe0\0\x04ab\xff\xe1\0\x06Exif\xff\xdb\0\x03c\xff\xda\0\x02"[..], b"\xff\xe1 is a part of the picture"].concat();
        assert_eq!(plain(b.clone()), [&b"\xff\xd8\xff\xe0\0\x04ab\xff\xdb\0\x03c\xff\xda\0\x02"[..], b"\xff\xe1 is a part of the picture"].concat());
        for n in 0..b.len() {
            plain(b[..n].to_vec());
        }
    }
    #[test]
    fn a_list_is_no_photo() {
        let d = std::env::temp_dir().join(format!("lp-still-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let made = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=64x64", "-frames:v", "1"])
            .args([d.join("a.png"), d.join("a.tif"), d.join("a.bmp")].iter().flat_map(|p| ["-frames:v".into(), "1".into(), p.as_os_str().to_owned()]))
            .status();
        if made.is_ok_and(|s| s.success()) {
            std::fs::write(d.join("b.heic"), "ffconcat version 1.0\nfile a.png\n").unwrap();
            let opens = |n: &str| run(Command::new("ffmpeg").args(["-v", "error", "-nostdin"]).args(input(&d.join(n), FILES)).args(JPEG)).is_some();
            assert!(opens("a.png") && opens("a.tif") && opens("a.bmp") && !opens("b.heic"));
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_picture_out_of_a_video() {
        let d = std::env::temp_dir().join(format!("lp-frame-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let t = Tools { ffmpeg: "ffmpeg".into(), ffprobe: None, version: String::new() };
        let make = |n: &str, long: &str| Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc=s=64x48:d={long}")]).arg(d.join(n)).status();
        // Shorter than where it looks first, and longer.
        if make("a.mkv", "0.4").is_ok_and(|s| s.success()) && make("b.mp4", "4").is_ok_and(|s| s.success()) {
            for n in ["a.mkv", "b.mp4"] {
                assert_eq!(jpeg(&t, &d.join(n)).and_then(|b| look_at(&b)).map(|x| (x.0, x.1)), Some((64, 48)), "{n}");
            }
            std::fs::write(d.join("c.mp4"), "ffconcat version 1.0\nfile b.mp4\n").unwrap();
            assert!(jpeg(&t, &d.join("c.mp4")).is_none());
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn turns() {
        let p = std::env::temp_dir().join(format!("lp-tilt-{}", std::process::id()));
        // The word in the picture itself says nothing.
        let mut b = b"\0\0\0\x10ftypheic\0\0\0\0\0\0\0\x0dmdatirot\x01".to_vec();
        std::fs::write(&p, &b).unwrap();
        assert_eq!(tilt(&p), 0);
        b.extend(b"\0\0\0\x15meta\0\0\0\x09irot\x03");
        std::fs::write(&p, &b).unwrap();
        assert_eq!(tilt(&p), 3);
        std::fs::remove_file(&p).unwrap();
    }
    #[test]
    fn pieces() {
        let v = serde_json::json!({"stream_groups": [{"index": 0, "components": [{"nb_tiles": 2, "width": 100, "height": 60, "horizontal_offset": 0, "vertical_offset": 0,
            "subcomponents": [{"stream_index": 0, "tile_horizontal_offset": 0, "tile_vertical_offset": 0}, {"stream_index": 1, "tile_horizontal_offset": 64, "tile_vertical_offset": 0}]}]}]});
        assert_eq!(together(&v, 3).unwrap(), format!("[0:g:0:0][0:g:0:1]xstack=inputs=2:layout=0_0|64_0,crop=100:60:0:0,transpose=1,{SCALE}[out]"));
        assert_eq!(together(&serde_json::json!({}), 0), None);
    }
}
