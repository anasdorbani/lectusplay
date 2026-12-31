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
}

pub fn load(dir: &Path, films: Option<&Path>) -> Set {
    let mut s: Set = fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    s.open.tmdb = !s.key.is_empty();
    // The folder of the start is always the one that was given now.
    s.folders.retain(|f| f.id != "films");
    if let Some(p) = films {
        let old = fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<Set>(&b).ok()).and_then(|s| s.folders.into_iter().find(|f| f.id == "films"));
        let path = p.to_string_lossy().into_owned();
        s.folders.insert(0, Folder { path, fixed: true, ..old.unwrap_or(Folder { id: "films".into(), name: "Films".into(), ..Folder::default() }) });
    }
    s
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
        let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let new = real(p);
        for f in self.folders.iter().filter(|f| f.id != but) {
            let old = real(Path::new(&f.path));
            if new.starts_with(&old) || old.starts_with(&new) {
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
