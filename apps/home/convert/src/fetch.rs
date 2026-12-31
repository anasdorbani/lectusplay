//! Gets ffmpeg for this system when the admin asks for it: the build of the Jellyfin project, which knows all graphics chips. The version and its sums are fixed here, so what comes is what was looked at.
//! It is a program of its own under the GPL 3; its source and licence are at the address below, which is noted beside it.

use crate::Tools;
use std::path::Path;

pub(crate) const VERSION: &str = "8.1.4-1";
const FROM: &str = "https://github.com/jellyfin/jellyfin-ffmpeg/releases/download";

/// The name of the system in the file, its kind, and its SHA-256.
fn ours() -> Option<(&'static str, &'static str, &'static str)> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => ("linux64-gpl", "tar.xz", "76c57d490b07fdcba9b36f1537350a7dae02fc3680a11563b113e8a3057f3d55"),
        ("linux", "aarch64") => ("linuxarm64-gpl", "tar.xz", "78a8a7b1f7fd26fa963f90961fba5aa8d58dc944c352ede54b0629808d02dfc8"),
        ("macos", "x86_64") => ("mac64-gpl", "tar.xz", "e91cdda8946919856b37df984298dedd7ef5ee41ab1f763236179af131e23cb5"),
        ("macos", "aarch64") => ("macarm64-gpl", "tar.xz", "351dd6c83ddf1645faf00e837160ee8f63f64b34722baf593aa10c84c6471d7f"),
        ("windows", "x86_64") => ("win64-clang-gpl", "zip", "df860b3624794a7b96ceed0010d5929a5a9074172a0ba1d81ba32ee172ba7439"),
        ("windows", "aarch64") => ("winarm64-clang-gpl", "zip", "b21480a77caa71727a9f86a9143bd9c3e14e60b9f76fa2bc981bf26847df2929"),
        _ => return None,
    })
}

/// Puts ffmpeg and ffprobe into `dir`. `on` gets 0 to 1. Afterwards [`crate::Converter::look_again`] finds it.
pub fn fetch_tools(dir: &Path, on: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<Tools, String> {
    let (name, kind, sum) = ours().ok_or("There is no ffmpeg to get for this system. Install the one of your system.")?;
    go(dir, &format!("{FROM}/v{VERSION}/jellyfin-ffmpeg_{VERSION}_portable_{name}.{kind}"), kind, sum, on, cancel)
}

#[cfg(not(feature = "fetch"))]
fn go(_: &Path, _: &str, _: &str, _: &str, _: &dyn Fn(f32), _: &dyn Fn() -> bool) -> Result<Tools, String> {
    Err("This Home cannot get programs.".into())
}

#[cfg(feature = "fetch")]
fn go(dir: &Path, url: &str, kind: &str, sum: &str, on: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<Tools, String> {
    use lectusplay_core::{Cancel, Guard, pass};
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    let words = |e: std::io::Error| crate::files::no_room(&e);
    std::fs::create_dir_all(dir).map_err(words)?;
    let half = dir.join(format!("new.{kind}"));
    struct Gone<'a>(&'a Path);
    impl Drop for Gone<'_> {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(self.0);
        }
    }
    let _gone = Gone(&half);
    // Every step on the way has to be a safe line to GitHub.
    let may: Guard = std::sync::Arc::new(|host, at| at.port() == 443 && ["github.com", "githubusercontent.com"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))));
    let mut r = pass(url, "LectusPlay Home", &[], "", &may, &Cancel::new()).map_err(|_| "GitHub, where ffmpeg is kept, does not answer.")?;
    if r.code != 200 {
        return Err(format!("GitHub, where ffmpeg is kept, said {}.", r.code));
    }
    let long: u64 = r.head("content-length").parse().unwrap_or(65 << 20);
    let (mut f, mut h, mut got, mut b) = (std::fs::File::create(&half).map_err(words)?, Sha256::new(), 0u64, vec![0; 256 << 10]);
    loop {
        if cancel() {
            return Err("Stopped.".into());
        }
        let n = r.read(&mut b).map_err(|_| "The line to GitHub broke off.")?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > 300 << 20 {
            return Err("What came is not ffmpeg.".into());
        }
        h.update(&b[..n]);
        f.write_all(&b[..n]).map_err(words)?;
        on((got as f32 / long as f32).min(1.) * 0.9);
    }
    drop(f);
    if h.finalize().iter().map(|x| format!("{x:02x}")).collect::<String>() != sum {
        return Err("What came is not the ffmpeg that was looked at, so it was thrown away.".into());
    }
    if kind == "zip" {
        unzip(&half, dir)?
    } else {
        untar(&half, dir)?
    }
    let _ = std::fs::write(
        dir.join("licence.txt"),
        format!(
            "ffmpeg {VERSION} of the Jellyfin project, under the GNU General Public License 3: https://www.gnu.org/licenses/gpl-3.0.txt\nFrom {url}\nIts source: https://github.com/jellyfin/jellyfin-ffmpeg/tree/v{VERSION}\n"
        ),
    );
    on(1.);
    crate::tools::look(&dir.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX))).ok_or("ffmpeg came, but does not start on this system.".into())
}

/// Only the two programs are taken, by their name, wherever they lie in it.
#[cfg(feature = "fetch")]
fn untar(from: &Path, dir: &Path) -> Result<(), String> {
    use std::io::{Read, Write};
    let words = |e: std::io::Error| crate::files::no_room(&e);
    let mut r = lzma_rust2::XzReader::new(std::io::BufReader::new(std::fs::File::open(from).map_err(words)?), true);
    let (mut found, mut h) = (0, [0u8; 512]);
    while found < 2 && r.read_exact(&mut h).is_ok() && h[0] != 0 {
        let name = String::from_utf8_lossy(h[..100].split(|x| *x == 0).next().unwrap_or(&[])).into_owned();
        let size = String::from_utf8_lossy(&h[124..136]);
        let size = u64::from_str_radix(size.trim_matches(|c: char| c == '\0' || c == ' '), 8).map_err(|_| "What came is broken.")?;
        let mut part = (&mut r).take(size);
        let last = name.rsplit('/').next().unwrap_or("");
        if (last == "ffmpeg" || last == "ffprobe") && matches!(h[156], b'0' | 0) {
            // A new file beside it, as the old one may run at the moment.
            let new = dir.join(format!("{last}.new"));
            let mut f = std::fs::File::create(&new).map_err(words)?;
            std::io::copy(&mut part, &mut f).map_err(words)?;
            f.flush().map_err(words)?;
            drop(f);
            #[cfg(unix)]
            std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(words)?;
            std::fs::rename(&new, dir.join(last)).map_err(words)?;
            found += 1;
        }
        std::io::copy(&mut part, &mut std::io::sink()).map_err(words)?;
        std::io::copy(&mut (&mut r).take(size.next_multiple_of(512) - size), &mut std::io::sink()).map_err(words)?;
    }
    if found == 2 { Ok(()) } else { Err("What came is broken.".into()) }
}

/// Every Windows since 2018 has a program for this.
#[cfg(feature = "fetch")]
fn unzip(from: &Path, dir: &Path) -> Result<(), String> {
    let tar = std::env::var_os("SystemRoot").map_or("tar".into(), |w| Path::new(&w).join("System32").join("tar.exe"));
    let mut c = crate::tools::command(&tar, false);
    c.arg("-xf").arg(from).arg("-C").arg(dir).args(["--strip-components=0", "*ffmpeg.exe", "*ffprobe.exe"]);
    crate::tools::run(&mut c, std::time::Duration::from_secs(300), 1 << 20, &|| false).map(|_| ()).map_err(|_| "ffmpeg could not be unpacked.".into())
}
