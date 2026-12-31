//! `settings.json` of the library: folders, language, keys. Only its owner may read it.

use crate::{Folder, FolderKind, Place, Places, Settings};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub folders: Vec<Folder>,
    #[serde(flatten)]
    pub open: Settings,
    /// The key of TMDB, or "".
    pub key: String,
    /// Their addresses may hold a key, too.
    pub podcasts: Vec<crate::casts::Sub>,
}

pub fn load(dir: &Path, films: &[PathBuf]) -> Set {
    let mut s: Set = fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    s.open.tmdb = !s.key.is_empty();
    // The folders of the start are always those that were given now; what the admin calls them stays.
    let (old, mut l): (Vec<Folder>, Vec<Folder>) = s.folders.drain(..).partition(|f| f.fixed || f.id == "films");
    for (n, p) in films.iter().enumerate() {
        let path = p.to_string_lossy().into_owned();
        if n > 0 {
            // One that is in the library already comes to the same, and nothing is in it twice.
            if let Some(f) = l.iter().find(|f| within(p, Path::new(&f.path)) || within(Path::new(&f.path), p)) {
                if f.path != path {
                    eprintln!("{path} is left out: it goes together with {}, which is in the library already.", f.path);
                }
                continue;
            }
        }
        let id = if n == 0 { "films".into() } else { crate::known::sum(path.as_bytes())[..8].to_string() };
        let name = if n == 0 { "Films".into() } else { p.file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned()) };
        let f = old.iter().find(|f| f.id == id).cloned().unwrap_or(Folder { id, name, ..Folder::default() });
        l.insert(n.min(l.len()), Folder { path, fixed: true, ..f });
    }
    s.folders = l;
    s
}
/// Whether `a` is `b` or lies in it.
fn within(a: &Path, b: &Path) -> bool {
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    real(a).starts_with(real(b))
}

/// Written beside and renamed, so there is always a whole one.
pub fn write_whole(path: &Path, b: &[u8], secret: bool) -> io::Result<()> {
    let new = path.with_extension(format!("{:?}.new", std::thread::current().id()).replace(['(', ')'], ""));
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if secret {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let _ = secret;
    let r = o.open(&new).and_then(|mut f| {
        f.write_all(b)?;
        f.sync_data()
    });
    let r = r.and_then(|()| fs::rename(&new, path));
    if r.is_err() {
        let _ = fs::remove_file(&new);
    }
    r
}

impl Set {
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let b = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_whole(&dir.join("settings.json"), &b, true).map_err(|_| "The settings could not be written. Is the disk full?".into())
    }

    /// Any of the settings but the key.
    pub fn change(&mut self, change: &Value) -> Result<(), String> {
        let Some(c) = change.as_object() else { return Err("These are no settings.".into()) };
        let mut v = serde_json::to_value(&self.open).map_err(|e| e.to_string())?;
        for (k, x) in c.iter().filter(|(k, _)| *k != "tmdb") {
            match v.get_mut(k) {
                Some(o) => *o = x.clone(),
                None => return Err(format!("There is no setting \"{k}\".")),
            }
        }
        let new: Settings = serde_json::from_value(v).map_err(|_| "A setting has a value it cannot have.".to_string())?;
        let code = |s: &str, n: std::ops::RangeInclusive<usize>| n.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic());
        if !code(&new.language, 2..=3) || !code(&new.country, 2..=2) {
            return Err("The language is written like \"en\", the country like \"US\".".into());
        }
        if !new.before.is_empty() && !self.folders.iter().any(|f| f.id == new.before && matches!(f.kind, FolderKind::Films | FolderKind::Home | FolderKind::Mixed)) {
            return Err("Choose a folder of the library with films or videos.".into());
        }
        if new.podcast_newest > 20 || !(1..=100_000).contains(&new.podcast_most) || !(1..=100_000).contains(&new.podcast_gb) {
            return Err("For podcasts: up to 20 of the newest, and at least one episode and 1 GB in all.".into());
        }
        self.open = Settings { language: new.language.to_lowercase(), country: new.country.to_uppercase(), ..new };
        Ok(())
    }

    pub fn add(&mut self, name: &str, path: &str, kind: FolderKind) -> Result<Folder, String> {
        let path = self.fits(path, "")?;
        let mut b = [0; 4];
        getrandom::getrandom(&mut b).map_err(|_| "No random numbers.".to_string())?;
        let name = Some(name.trim()).filter(|n| !n.is_empty()).map_or_else(|| Path::new(&path).file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned()), Into::into);
        let f = Folder { id: b.iter().map(|b| format!("{b:02x}")).collect(), name, path, kind, fixed: false };
        self.folders.push(f.clone());
        Ok(f)
    }
    /// The folder is there, may be read, and no other one of the library is it, in it or around it.
    pub fn fits(&self, path: &str, but: &str) -> Result<String, String> {
        let p = Path::new(path.trim());
        if !p.is_absolute() || hidden(p) {
            return Err("Choose a folder of this computer.".into());
        }
        match fs::read_dir(p) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err("LectusPlay may not look into this folder.".into()),
            Err(_) => return Err("This folder is not there.".into()),
        }
        for f in self.folders.iter().filter(|f| f.id != but) {
            if within(p, Path::new(&f.path)) || within(Path::new(&f.path), p) {
                return Err(format!("This folder already belongs to \"{}\".", f.name));
            }
        }
        Ok(p.to_string_lossy().into_owned())
    }
}

/// What nobody keeps films in.
fn hidden(p: &Path) -> bool {
    const SYSTEM: [&str; 12] = ["/proc", "/sys", "/dev", "/run", "/boot", "/etc", "/bin", "/sbin", "/lib", "/lib64", "/usr", "/tmp/.X11-unix"];
    // Removable disks are often under /run/media.
    !p.starts_with("/run/media") && p != Path::new("/run") && SYSTEM.iter().any(|s| p.starts_with(s))
}

/// The folders in a folder, to choose from. "" begins at the top.
pub fn places(path: &str) -> Result<Places, String> {
    let p = if path.is_empty() { PathBuf::from("/") } else { PathBuf::from(path) };
    if !p.is_absolute() || p.components().any(|c| c.as_os_str() == "..") || hidden(&p) {
        return Err("This folder cannot be chosen.".into());
    }
    let l = fs::read_dir(&p).map_err(|e| if e.kind() == io::ErrorKind::PermissionDenied { "LectusPlay may not look into this folder." } else { "This folder is not there." })?;
    let mut folders: Vec<Place> = l
        .flatten()
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(n, p)| !n.starts_with(['.', '$', '@']) && !["lost+found", "System Volume Information"].contains(&n.as_str()) && !hidden(p) && p.is_dir())
        .map(|(name, p)| Place { name, path: p.to_string_lossy().into_owned() })
        .collect();
    folders.sort_by_key(|f| crate::names::order(&f.name));
    Ok(Places { path: p.to_string_lossy().into_owned(), up: p.parent().map(|u| u.to_string_lossy().into_owned()).unwrap_or_default(), folders })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_the_start() {
        let d = std::env::temp_dir().join(format!("lp-start-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let p: Vec<PathBuf> = ["one", "two", "three", "two/in it"].iter().map(|n| d.join(n)).collect();
        p.iter().for_each(|p| fs::create_dir_all(p).unwrap());
        let short = |s: &Set| s.folders.iter().map(|f| format!("{} {} {}", f.id == "films", f.name, f.fixed)).collect::<Vec<_>>().join(", ");
        let mut s = load(&d, &p[..2]);
        assert_eq!(short(&s), "true Films true, false two true");
        s.folders[1].name = "Shows".into();
        let id = s.add("Mine", &p[2].to_string_lossy(), FolderKind::Films).unwrap().id;
        s.save(&d).unwrap();
        // The same number and name at every start. One that was added in the app stays the app's, and what lies in another is not taken twice.
        let again = load(&d, &p);
        assert_eq!((short(&again), &again.folders[1].id, &again.folders[2].id), ("true Films true, false Shows true, false Mine false".into(), &s.folders[1].id, &id));
        // Not given any more.
        assert_eq!((short(&load(&d, &[])), short(&load(&d, &p[1..2]))), ("false Mine false".into(), "true Films true, false Mine false".into()));
        fs::remove_dir_all(&d).unwrap();
    }
}
