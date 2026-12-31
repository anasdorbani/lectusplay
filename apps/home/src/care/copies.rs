//! Copies of everything: where they lie, which there are, and making one.

use super::pack::{self, About, Bad};
use crate::keep::{Keep, now};
use crate::records::Json;
use jiff::civil::{Weekday, time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

/// So many stay; the oldest go when a new one was made.
const KEPT: usize = 5;
const END: &str = ".copy";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    /// By itself, in the night to Sunday.
    pub weekly: bool,
    /// Where they lie; "" is `backup` in the data folder.
    pub folder: String,
}
impl Default for Set {
    fn default() -> Set {
        Set { weekly: true, folder: String::new() }
    }
}
impl Set {
    pub fn load(data: &Path) -> Set {
        fs::read(data.join("care/settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, data: &Path) -> io::Result<()> {
        write_whole(&data.join("care/settings.json"), &serde_json::to_vec_pretty(self)?)
    }
    pub fn at(&self, data: &Path) -> PathBuf {
        if self.folder.is_empty() { data.join("backup") } else { PathBuf::from(&self.folder) }
    }
}

/// Whole or not at all.
pub fn write_whole(at: &Path, b: &[u8]) -> io::Result<()> {
    let dir = at.parent().unwrap_or(at);
    fs::create_dir_all(dir)?;
    let part = at.with_extension("part");
    let mut f = pack::new_file(&part)?;
    io::Write::write_all(&mut f, b)?;
    f.sync_all()?;
    fs::rename(part, at)?;
    pack::settle(dir);
    Ok(())
}

/// A copy has the logins of services in it and is not locked: nobody else on this computer looks into a folder that is made for them.
fn new_folder(at: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(at)
}
fn own_folder(at: &Path) -> io::Result<()> {
    if !at.is_dir() {
        fs::create_dir_all(at.parent().unwrap_or(at))?;
        new_folder(at)?;
    }
    #[cfg(unix)]
    let _ = fs::set_permissions(at, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    Ok(())
}

/// Whether copies can lie there: the folder is made when only it is missing, and tried.
pub fn fits(data: &Path, folder: &str) -> Result<(), String> {
    if folder.is_empty() {
        return Ok(());
    }
    let p = Path::new(folder);
    if !p.is_absolute() || folder.len() > 1000 {
        return Err("Write the whole way to the folder, from the top of the disk.".into());
    }
    if !p.is_dir() {
        new_folder(p).map_err(|_| "That folder is not there.".to_string())?;
    }
    let (real, own) = (fs::canonicalize(p).unwrap_or(p.into()), fs::canonicalize(data).unwrap_or(data.into()));
    if real.starts_with(&own) && real != own.join("backup") {
        return Err("That is a folder Home needs for itself. Choose another one.".into());
    }
    let probe = p.join(format!(".lectusplay-{}", std::process::id()));
    let r = pack::new_file(&probe).map_err(|_| "LectusPlay Home may not write into that folder.".to_string());
    let _ = fs::remove_file(probe);
    r.map(drop)
}

/// The name of a copy says when it was made here, and why. Nothing else is ever read or thrown away in the folder.
fn parts(id: &str) -> Option<(i64, &str)> {
    let (when, why) = id.strip_prefix("lectusplay-")?.strip_suffix(END)?.rsplit_once('-')?;
    let good = matches!(why, "week" | "update" | "back" | "hand" | "brought");
    let when = jiff::civil::DateTime::strptime("%Y%m%d-%H%M%S-%f", when).ok()?.to_zoned(TimeZone::UTC).ok()?;
    good.then(|| (when.timestamp().as_millisecond(), why))
}
/// The names, the newest first.
fn names(folder: &Path) -> Vec<String> {
    let mut l: Vec<String> = fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| parts(n).is_some()).collect();
    l.sort_by(|a, b| b.cmp(a));
    l
}
pub fn find(folder: &Path, id: &str) -> Option<PathBuf> {
    parts(id)?;
    Some(folder.join(id)).filter(|p| p.is_file())
}
pub fn list(folder: &Path) -> Vec<Value> {
    let one = |id: String| {
        let at = folder.join(&id);
        let (here, why) = parts(&id)?;
        let bytes = fs::metadata(&at).ok()?.len();
        Some(match pack::about(&at) {
            Ok(a) => json!({"id": id, "made": a.made, "why": why, "version": a.version, "home": a.name, "bytes": bytes}),
            Err(Bad::Newer(v)) => json!({"id": id, "made": here, "why": why, "version": v, "bytes": bytes, "newer": true}),
            Err(_) => json!({"id": id, "made": here, "why": why, "version": "", "bytes": bytes, "broken": true}),
        })
    };
    names(folder).into_iter().filter_map(one).collect()
}
/// When the last one was made here; one that somebody brought says nothing about today.
pub fn last(folder: &Path) -> Option<i64> {
    names(folder).iter().filter_map(|n| parts(n)).find(|p| p.1 != "brought").map(|p| p.0)
}
fn prune(folder: &Path, spare: &str) {
    for n in names(folder).into_iter().skip(KEPT).filter(|n| n != spare) {
        let _ = fs::remove_file(folder.join(n));
    }
    // What a kill left there.
    for e in fs::read_dir(folder).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(|n| n.starts_with(".lectusplay-") && n.ends_with(".part"))
            && e.metadata().is_ok_and(|m| m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|t| t.as_secs() > 86_400)))
        {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// A name nobody has yet, and the one it has until it is whole.
fn new_name(folder: &Path, why: &str) -> (String, PathBuf) {
    let mut at = now();
    loop {
        let t = Timestamp::from_millisecond(at).unwrap_or_default();
        let id = format!("lectusplay-{}-{why}{END}", t.strftime("%Y%m%d-%H%M%S-%3f"));
        if !folder.join(&id).exists() {
            let part = folder.join(format!(".{id}.part"));
            return (id, part);
        }
        at += 1;
    }
}

/// The number of the home in a `home.jsonl`; none when it is not one, or damaged before its last line.
pub fn home_of(at: &Path) -> Option<String> {
    let mut r = BufReader::new(fs::File::open(at).ok()?);
    let (mut home, mut b, mut bad) = (None, vec![], false);
    loop {
        b.clear();
        if r.read_until(b'\n', &mut b).ok()? == 0 {
            return home;
        }
        // Only the last one may be cut off.
        if bad {
            return None;
        }
        match std::str::from_utf8(&b).ok().and_then(Json::read) {
            Some(j) if j.str("home").len() == 16 => home = Some(j.str("home").to_string()),
            Some(Json::Map(_)) => {}
            _ => bad = true,
        }
    }
}

/// Makes one, reads it once more as a whole, and only then gives it its name. `keep` is the Home that runs; without it nobody writes there now.
pub fn make(data: &Path, set: &Set, why: &str, name: &str, version: &str, keep: Option<&Keep>, spare: &str) -> Result<String, Bad> {
    let folder = set.at(data);
    // The own one is made; one that was chosen is on a disk that may be off.
    if set.folder.is_empty() {
        own_folder(&folder)?;
    } else if !folder.is_dir() {
        return Err(Bad::Disk("The folder for the copies is not there.".into()));
    }
    let (file, still) = (data.join("home.jsonl"), data.join("care/now.part"));
    if let Some(k) = keep {
        fs::create_dir_all(data.join("care"))?;
        drop(pack::new_file(&still)?);
        // Nobody writes a record meanwhile, so it ends with a whole line.
        let _all = k.all();
        fs::copy(&file, &still)?;
    }
    let home = keep.map(|k| k.id.clone()).or_else(|| home_of(&file)).unwrap_or_default();
    let l = pack::all(data).into_iter().map(|n| if keep.is_some() && n == "home.jsonl" { (n, still.clone()) } else { (n.clone(), data.join(n)) }).collect::<Vec<_>>();
    let (id, part) = new_name(&folder, why);
    let about = About { home, name: name.into(), version: version.into(), made: now(), why: why.into() };
    let r = pack::write(&part, &about, &l).map_err(Bad::from).and_then(|()| take_in(&folder, &part, &id));
    let _ = fs::remove_file(still);
    r?;
    prune(&folder, spare);
    Ok(id)
}
/// Checks one that was written and gives it its name.
fn take_in(folder: &Path, part: &Path, id: &str) -> Result<(), Bad> {
    let mut has = false;
    let r = pack::read(part, &mut |n, _| {
        has |= n == "home.jsonl";
        Ok(())
    });
    let r = r.and_then(|_| if has { Ok(fs::rename(part, folder.join(id))?) } else { Err(Bad::Broken) });
    if r.is_err() {
        let _ = fs::remove_file(part);
    }
    pack::settle(folder);
    r
}
/// One that somebody brought: `at` is the file as it came, without its lock. The `home.jsonl` of an older Home is one, too.
pub fn bring(data: &Path, set: &Set, at: &Path) -> Result<String, Bad> {
    let folder = set.at(data);
    if set.folder.is_empty() {
        own_folder(&folder)?;
    }
    let (id, part) = new_name(&folder, "brought");
    match (pack::about(at), home_of(at)) {
        (Err(Bad::Broken), Some(home)) => {
            let about = About { home, made: fs::metadata(at)?.modified().map_or(0, |t| Timestamp::try_from(t).map_or(0, |t| t.as_millisecond())), why: "hand".into(), ..About::default() };
            pack::write(&part, &about, &[("home.jsonl".into(), at.into())])?;
        }
        (r, _) => {
            r?;
            io::copy(&mut fs::File::open(at)?, &mut pack::new_file(&part)?)?;
        }
    }
    take_in(&folder, &part, &id)?;
    prune(&folder, &id);
    Ok(id)
}

/// Three in the night to Sunday, the last time before `t`.
fn sunday(t: &Zoned) -> Option<Zoned> {
    let back = t.weekday().since(Weekday::Sunday);
    let at = |days: i8| t.date().checked_sub(i64::from(days).days()).ok()?.to_datetime(time(3, 0, 0, 0)).to_zoned(t.time_zone().clone()).ok();
    at(back).filter(|s| s <= t).or_else(|| at(back + 7))
}
/// Whether it is time for the one of the week. A computer that was off then makes up for it.
pub fn is_due(t: &Zoned, last: Option<i64>) -> bool {
    sunday(t).is_some_and(|s| last.is_none_or(|l| l < s.timestamp().as_millisecond()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_week() {
        let z = |s: &str| s.parse::<Zoned>().unwrap();
        let ms = |s: &str| Some(z(s).timestamp().as_millisecond());
        // 2027-01-03 is a Sunday.
        for (now, due) in [
            ("2027-01-03T02:59[Europe/Berlin]", "2026-12-27T03:00[Europe/Berlin]"),
            ("2027-01-03T03:00[Europe/Berlin]", "2027-01-03T03:00[Europe/Berlin]"),
            ("2027-01-09T23:00[America/New_York]", "2027-01-03T03:00[America/New_York]"),
        ] {
            assert_eq!(sunday(&z(now)), Some(z(due)), "{now}");
        }
        let now = z("2027-01-05T12:00[Europe/Berlin]");
        assert!(is_due(&now, None) && is_due(&now, ms("2027-01-03T02:00[Europe/Berlin]")) && !is_due(&now, ms("2027-01-03T03:00[Europe/Berlin]")));
        // The night in which the clock jumps over three: there is still one.
        assert!(sunday(&z("2027-03-28T12:00[Europe/Berlin]")).is_some());
    }
}
