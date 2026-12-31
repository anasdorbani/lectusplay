//! Putting a copy back. First everything is unpacked and checked in `care/back.part`; giving that its name is the one moment that counts. Then Home stops, and [`finish`] puts the files in their places.
//! A kill at any moment leaves either everything as it was, or something that `finish` ends at the next start.

use super::copies::{home_of, write_whole};
use super::pack::{self, About, Bad};
use crate::keep::{Keep, merged};
use std::fs;
use std::io;
use std::path::Path;

/// Unpacks a copy beside everything else.
pub fn stage(data: &Path, copy: &Path) -> Result<About, Bad> {
    let part = data.join("care/back.part");
    let r = unpack(&part, copy);
    if r.is_err() {
        let _ = fs::remove_dir_all(&part);
    }
    r
}
fn unpack(part: &Path, copy: &Path) -> Result<About, Bad> {
    if part.exists() {
        fs::remove_dir_all(part)?;
    }
    fs::create_dir_all(part.join("files"))?;
    let about = pack::read(copy, &mut |name, from| {
        let to = part.join("files").join(name);
        fs::create_dir_all(to.parent().unwrap_or(part))?;
        let mut f = pack::new_file(&to)?;
        io::copy(from, &mut f)?;
        f.sync_all()
    })?;
    if home_of(&part.join("files/home.jsonl")).is_none_or(|h| h != about.home) {
        return Err(Bad::Broken);
    }
    pack::settle(&part.join("files"));
    pack::settle(part);
    Ok(about)
}
/// From here on it will be put back.
pub fn decide(data: &Path) -> io::Result<()> {
    fs::rename(data.join("care/back.part"), data.join("care/back"))?;
    pack::settle(&data.join("care"));
    Ok(())
}

/// What is not that of the copy when it is the same home: keys that were taken back since stay so, and what says where things went. So does all of `care/`: what was watched, messages, keys and links.
const STAYS: [&str; 4] = ["web-key", "own-films", "library/moved.json", "away.json"];

/// Ends what was decided, while nothing else is open. True when there was something.
pub fn finish(data: &Path, name: &str) -> io::Result<bool> {
    let back = data.join("care/back");
    let _ = fs::remove_dir_all(data.join("care/back.gone"));
    if !back.is_dir() {
        return Ok(false);
    }
    let files = back.join("files");
    if !back.join("ready").exists() {
        if let Err(e) = ready(data, name, &files) {
            // Nothing was touched yet.
            let _ = fs::rename(&back, data.join("care/back.gone"));
            return Err(e);
        }
        write_whole(&back.join("ready"), b"")?;
    }
    for f in pack::all(&files) {
        move_to(&files.join(&f), &data.join(&f))?;
    }
    fs::rename(&back, data.join("care/back.gone"))?;
    pack::settle(&data.join("care"));
    let _ = fs::remove_dir_all(data.join("care/back.gone"));
    Ok(true)
}

/// Brings the records together, and takes out what stays as it is.
pub(super) fn ready(data: &Path, name: &str, files: &Path) -> io::Result<()> {
    let (now, then) = (Keep::open(data, name)?, Keep::open(files, name)?);
    let same = now.id == then.id;
    let text = merged(&now, &then);
    drop((now, then));
    write_whole(&files.join("home.jsonl"), text.as_bytes())?;
    if !same {
        elsewhere(data, files)?;
    }
    let stays = |f: &str| STAYS.contains(&f) || f.starts_with("care/");
    for f in pack::all(files).iter().filter(|f| same && stays(f) && data.join(f).exists()) {
        match fs::remove_file(files.join(f)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// The ways in from outside on another computer: another place has other proxies, so the address of the copy comes switched off. One that was set here stays.
fn elsewhere(data: &Path, files: &Path) -> io::Result<()> {
    let read = |d: &Path| fs::read(d.join("away.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let new = match (read(data), read(files)) {
        (Some(here), _) if here["own"]["address"].as_str().is_some_and(|a| !a.is_empty()) => here,
        (_, Some(mut j)) => {
            match j.get_mut("own").and_then(|o| o.as_object_mut()) {
                Some(own) => drop(own.insert("on".into(), false.into())),
                None => j = serde_json::json!({}),
            }
            j
        }
        // One that cannot be read says nothing.
        _ => serde_json::json!({}),
    };
    if files.join("away.json").exists() { write_whole(&files.join("away.json"), new.to_string().as_bytes()) } else { Ok(()) }
}

pub(super) fn move_to(from: &Path, to: &Path) -> io::Result<()> {
    let dir = to.parent().unwrap_or(to);
    fs::create_dir_all(dir)?;
    if fs::rename(from, to).is_err() {
        // On another disk.
        let part = to.with_extension("part");
        let mut f = pack::new_file(&part)?;
        io::copy(&mut fs::File::open(from)?, &mut f)?;
        f.sync_all()?;
        fs::rename(part, to)?;
        pack::settle(dir);
        fs::remove_file(from)?;
    }
    pack::settle(dir);
    Ok(())
}
