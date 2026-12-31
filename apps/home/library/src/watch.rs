//! Hears of new files at once, where the system can tell. A copied season is one look: it waits until all is quiet.

use crate::look::Want;
use crate::{Folder, FolderKind, Library, lock, tree};
use notify::event::{AccessKind, AccessMode, EventKind, ModifyKind};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// What is always being written does not keep the rest from being seen.
const LONGEST: Duration = Duration::from_secs(60);
const CHECK: Duration = Duration::from_secs(30);
const MANY: usize = 2000;
/// Something was missed: everything has to be looked at.
const ALL: &str = "*";
/// Disks of other computers and the like, which do not tell what others do on them.
const FAR: [&str; 15] = ["nfs", "cifs", "smb", "9p", "fuse", "virtiofs", "afs", "ceph", "gluster", "davfs", "lustre", "vboxsf", "vmhgfs", "drvfs", "prl_fs"];

/// Which disk and folder is there now, and what is mounted below it. Another one is watched anew.
#[derive(Clone, Debug, Default, PartialEq)]
struct Who {
    at: (u64, u64),
    mounts: Vec<(PathBuf, String)>,
}
struct Watched {
    path: String,
    who: Option<Who>,
    /// None where it is not possible. Watching ends with it.
    _by: Option<RecommendedWatcher>,
}
struct Heard {
    dirs: HashSet<String>,
    first: Instant,
    last: Instant,
}

impl Library {
    pub(crate) fn watcher(self: Arc<Self>) {
        // Tests that say themselves when to look.
        if self.settle == 0 {
            return;
        }
        let (tell, hear) = channel::<(String, String)>();
        let mut on: HashMap<String, Watched> = HashMap::new();
        let mut heard: HashMap<String, Heard> = HashMap::new();
        let (mut folders, mut checked) = (vec![], None::<Instant>);
        while !self.over.load(SeqCst) {
            let now = self.folders();
            if now != folders || checked.is_none_or(|t| t.elapsed() > CHECK) {
                self.watch(&now, &mut on, &tell);
                (folders, checked) = (now, Some(Instant::now()));
            }
            match hear.recv_timeout(Duration::from_millis(500)) {
                Ok(first) => {
                    for (folder, dir) in std::iter::once(first).chain(hear.try_iter().take(10_000)) {
                        let h = heard.entry(folder).or_insert_with(|| Heard { dirs: HashSet::new(), first: Instant::now(), last: Instant::now() });
                        h.last = Instant::now();
                        h.dirs.insert(dir);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let quiet = Duration::from_secs(self.settle as u64);
            heard.retain(|folder, h| {
                let wait = h.last.elapsed() < quiet && h.first.elapsed() < LONGEST;
                if !wait {
                    let dirs = std::mem::take(&mut h.dirs);
                    self.want(folder, if dirs.contains(ALL) || dirs.len() > MANY { Want::Full } else { Want::Dirs(dirs) });
                }
                wait
            });
        }
    }

    fn watch(&self, folders: &[Folder], on: &mut HashMap<String, Watched>, tell: &Sender<(String, String)>) {
        let folders: Vec<&Folder> = folders.iter().filter(|f| !matches!(f.kind, FolderKind::Music | FolderKind::Photos | FolderKind::Books | FolderKind::AudioBooks)).collect();
        on.retain(|id, _| folders.iter().any(|f| f.id == *id));
        let mounts = mounts();
        for f in folders {
            if self.over.load(SeqCst) {
                return;
            }
            let who = who(Path::new(&f.path), &mounts);
            let old = on.get(&f.id);
            if old.is_some_and(|w| w.path == f.path && w.who == who) {
                continue;
            }
            let began = old.is_none();
            // The old watches are given back before new ones are asked for.
            on.remove(&f.id);
            let by = who.as_ref().filter(|w| !is_far(Path::new(&f.path), &w.mounts)).and_then(|_| hear(f, tell.clone()));
            {
                let mut l = lock(&self.watched);
                // Only here is it certain that nothing is missed.
                if by.is_some() && cfg!(target_os = "linux") {
                    l.insert(f.id.clone())
                } else {
                    l.remove(&f.id)
                };
            }
            // What changed until now, or a disk that came or went.
            if by.is_some() || !began {
                self.want(&f.id, Want::Quick);
            }
            on.insert(f.id.clone(), Watched { path: f.path.clone(), who, _by: by });
        }
        lock(&self.watched).retain(|id| on.contains_key(id));
    }
}

fn hear(f: &Folder, tell: Sender<(String, String)>) -> Option<RecommendedWatcher> {
    let root = PathBuf::from(&f.path);
    let real = fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    let id = f.id.clone();
    let mut w = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
        for d in dirs(e, &root, &real) {
            let _ = tell.send((id.clone(), d));
        }
    })
    .ok()?;
    match w.watch(Path::new(&f.path), RecursiveMode::Recursive) {
        Ok(()) => Some(w),
        Err(e) => {
            // Mostly there are more folders than the system lets one program watch.
            eprintln!(
                "\"{}\" cannot be watched and is looked at every quarter of an hour: {}",
                f.name,
                matches!(e.kind, notify::ErrorKind::MaxFilesWatch).then(|| "it has too many folders".into()).unwrap_or(e.to_string())
            );
            None
        }
    }
}

/// The folders to read again after an event, by their ways.
fn dirs(e: notify::Result<notify::Event>, root: &Path, real: &Path) -> Vec<String> {
    let Ok(e) = e else { return vec![ALL.into()] };
    if e.need_rescan() {
        return vec![ALL.into()];
    }
    // Only names say what came and went; what else happens counts only for files that are ours.
    let names = matches!(e.kind, EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) | EventKind::Any);
    let written = matches!(e.kind, EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Any) | EventKind::Access(AccessKind::Close(AccessMode::Write)));
    if !names && !written {
        return vec![];
    }
    let way = |p: &PathBuf| {
        let p = p.strip_prefix(root).or_else(|_| p.strip_prefix(real)).ok()?;
        let l: Option<Vec<&str>> = p.components().map(|c| c.as_os_str().to_str()).collect();
        let l = l?;
        let name = l.last().copied().unwrap_or("");
        let own = [".ignore", ".nomedia"].contains(&name);
        if l.iter().any(|n| n.starts_with('.')) && !own || !names && !own && !tree::wanted(name) {
            return None;
        }
        Some(l[..l.len().saturating_sub(1)].join("/"))
    };
    e.paths.iter().filter_map(way).collect()
}

/// Every place where a disk is, and its sort. Only Linux tells this so easily.
fn mounts() -> Vec<(PathBuf, String)> {
    let text = fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let line = |l: &str| {
        let mut w = l.split(' ').skip(1);
        let at = w.next()?.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
        Some((PathBuf::from(at), w.next()?.to_string()))
    };
    text.lines().filter_map(line).collect()
}
/// None when nothing is there. The mounts are the one it is on, and those below it.
fn who(path: &Path, mounts: &[(PathBuf, String)]) -> Option<Who> {
    let m = fs::metadata(path).ok().filter(|m| m.is_dir())?;
    #[cfg(unix)]
    let at = {
        use std::os::unix::fs::MetadataExt;
        (m.dev(), m.ino())
    };
    #[cfg(not(unix))]
    let at = {
        let _ = m;
        (0, 0)
    };
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    // The last of the same place lies on top.
    let on = mounts.iter().filter(|m| real.starts_with(&m.0)).max_by_key(|m| m.0.as_os_str().len());
    let below = mounts.iter().filter(|m| m.0.starts_with(&real) && m.0 != real);
    Some(Who { at, mounts: on.into_iter().chain(below).cloned().collect() })
}
fn is_far(path: &Path, mounts: &[(PathBuf, String)]) -> bool {
    path.to_string_lossy().starts_with("\\\\") || mounts.iter().any(|m| m.1 != "fuseblk" && FAR.iter().any(|f| m.1.starts_with(f)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::Event;
    use notify::event::{CreateKind, DataChange};

    #[test]
    fn what_to_read_again() {
        let ask = |kind, p: &str| dirs(Ok(Event::new(kind).add_path(p.into())), Path::new("/films"), Path::new("/disk/films"));
        let (new, data) = (EventKind::Create(CreateKind::Any), EventKind::Modify(ModifyKind::Data(DataChange::Any)));
        assert_eq!(ask(new, "/films/a/b.mkv"), ["a"]);
        assert_eq!(ask(new, "/disk/films/a/A film 2010"), ["a"]);
        assert_eq!(ask(new, "/films/x.mkv"), [""]);
        assert_eq!((ask(data, "/films/a/b.mkv.part").len(), ask(data, "/films/a/b.mkv").len(), ask(new, "/films/.trash/b.mkv").len(), ask(new, "/films/a/.ignore").len()), (0, 1, 0, 1));
        assert!(ask(EventKind::Access(AccessKind::Open(AccessMode::Any)), "/films/a/b.mkv").is_empty());
        assert_eq!(dirs(Err(notify::Error::generic("x")), Path::new("/"), Path::new("/")), [ALL]);
    }

    #[test]
    fn far_disks() {
        let l = |s: &[(&str, &str)]| s.iter().map(|(a, b)| (PathBuf::from(a), b.to_string())).collect::<Vec<_>>();
        let tmp = fs::canonicalize(std::env::temp_dir()).unwrap();
        let here = tmp.to_str().unwrap();
        let all = l(&[("/", "ext4"), (here, "tmpfs"), ("/other", "nfs4")]);
        let w = who(&tmp, &all).unwrap();
        assert_eq!(w.mounts, l(&[(here, "tmpfs")]));
        assert!(!is_far(&tmp, &w.mounts) && who(Path::new("/not here"), &all).is_none());
        let below = format!("{here}/disk");
        assert!(is_far(&tmp, &who(&tmp, &l(&[("/", "ext4"), (&below, "cifs")])).unwrap().mounts));
        assert!(!is_far(&tmp, &l(&[("/", "fuseblk")])) && is_far(&tmp, &l(&[("/", "fuse.sshfs")])) && is_far(Path::new("\\\\nas\\films"), &[]));
    }
}
