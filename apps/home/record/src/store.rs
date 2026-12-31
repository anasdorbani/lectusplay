//! What is kept: one file with a line for each change, `{"k":...,"v":...}`, the last one counts. A line that was cut off by a power failure is left out. No login and no address of a service is ever in it.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub struct Store {
    path: PathBuf,
    file: File,
    all: BTreeMap<String, Value>,
    lines: usize,
}

fn open(p: &Path, fresh: bool) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create(true).truncate(fresh);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(p)
}

impl Store {
    pub fn open(path: &Path) -> io::Result<Store> {
        let mut file = open(path, false)?;
        let mut b = vec![];
        file.read_to_end(&mut b)?;
        // Behind the last whole line everything goes, so that the next one does not hang on half of another.
        let whole = b.iter().rposition(|x| *x == b'\n').map_or(0, |i| i + 1);
        if whole < b.len() {
            file.set_len(whole as u64)?;
        }
        file.seek(SeekFrom::Start(whole as u64))?;
        let mut s = Store { path: path.into(), file, all: BTreeMap::new(), lines: 0 };
        for l in b[..whole].split(|x| *x == b'\n').filter(|l| !l.is_empty()) {
            s.lines += 1;
            let Ok(Value::Object(mut m)) = serde_json::from_slice(l) else { continue };
            let (Some(Value::String(k)), Some(v)) = (m.remove("k"), m.remove("v")) else { continue };
            s.take(k, v);
        }
        Ok(s)
    }

    fn take(&mut self, k: String, v: Value) {
        if v.is_null() {
            self.all.remove(&k)
        } else {
            self.all.insert(k, v)
        };
    }

    /// On the disk when this comes back.
    pub fn put(&mut self, k: &str, v: Value) -> io::Result<()> {
        if self.all.get(k).unwrap_or(&Value::Null) == &v {
            return Ok(());
        }
        let line = json!({"k": k, "v": v}).to_string() + "\n";
        let at = self.file.stream_position()?;
        if let Err(e) = self.file.write_all(line.as_bytes()).and_then(|()| self.file.sync_data()) {
            // Half a line must not stay in front of the next one.
            let _ = self.file.set_len(at).and_then(|()| self.file.seek(SeekFrom::Start(at)));
            return Err(e);
        }
        self.lines += 1;
        self.take(k.into(), v);
        if self.lines > 200 + self.all.len() * 4 {
            self.tidy()?;
        }
        Ok(())
    }
    pub fn set(&mut self, k: &str, v: &impl Serialize) -> io::Result<()> {
        self.put(k, serde_json::to_value(v)?)
    }

    /// Only what counts, in a new file that takes the place of the old one in one go.
    fn tidy(&mut self) -> io::Result<()> {
        let new = self.path.with_extension("new");
        let mut f = open(&new, true)?;
        let text: String = self.all.iter().map(|(k, v)| json!({"k": k, "v": v}).to_string() + "\n").collect();
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::rename(&new, &self.path)?;
        if let Some(d) = self.path.parent().and_then(|d| File::open(d).ok()) {
            let _ = d.sync_all();
        }
        self.file = f;
        self.lines = self.all.len();
        Ok(())
    }

    pub fn get<T: DeserializeOwned>(&self, k: &str) -> Option<T> {
        serde_json::from_value(self.all.get(k)?.clone()).ok()
    }
    /// All whose names begin like this, without that begin.
    pub fn list<T: DeserializeOwned>(&self, of: &str) -> Vec<(String, T)> {
        self.all.range(of.to_string()..).take_while(|x| x.0.starts_with(of)).filter_map(|(k, v)| Some((k[of.len()..].to_string(), serde_json::from_value(v.clone()).ok()?))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_after_any_cut() {
        let p = std::env::temp_dir().join(format!("record-store-{}", std::process::id()));
        let _ = fs::remove_file(&p);
        let mut s = Store::open(&p).unwrap();
        for i in 0..5 {
            s.put("a|1", json!(i)).unwrap();
        }
        s.put("a|2", json!({"x": 1})).unwrap();
        s.put("b", json!(1)).unwrap();
        s.put("b", Value::Null).unwrap();
        let whole = fs::read(&p).unwrap();
        for n in 0..whole.len() {
            fs::write(&p, &whole[..n]).unwrap();
            let mut s = Store::open(&p).unwrap();
            s.put("z", json!("é")).unwrap();
            assert_eq!(Store::open(&p).unwrap().get::<String>("z").as_deref(), Some("é"), "cut at {n}");
        }
        fs::write(&p, &whole).unwrap();
        let mut s = Store::open(&p).unwrap();
        assert_eq!((s.list::<Value>("a|").len(), s.get::<i32>("a|1"), s.get::<i32>("b")), (2, Some(4), None));
        for i in 0..1000 {
            s.put("a|1", json!(i)).unwrap();
        }
        assert!(s.lines < 250);
        drop(s);
        assert_eq!(Store::open(&p).unwrap().get::<i32>("a|1"), Some(999));
        let _ = fs::remove_file(&p);
    }
}
