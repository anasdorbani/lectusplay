//! A text for whoever helps: how this Home stands, and what happened, without names, titles, folders, addresses and keys.

use super::diary::{Entry, clean};
use super::{Care, VERSION, copies, disks};
use crate::web::Home;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;

fn time(ms: i64) -> String {
    Timestamp::from_millisecond(ms).unwrap_or_default().to_zoned(TimeZone::system()).strftime("%Y-%m-%d %H:%M:%S").to_string()
}
/// What happened by its short name; of what belongs to it only what says nothing about anybody.
fn entry(e: &Entry) -> String {
    let mut s = format!("{}  {}", time(e.t), e.what);
    for (k, v) in e.with.iter().filter(|(k, _)| matches!(k.as_str(), "version" | "error" | "place" | "free" | "count" | "kind" | "why")) {
        let v = v.as_str().map_or(v.to_string(), |t| without_places(&clean(t)));
        let _ = write!(s, "  {k}: {v}");
    }
    s
}
/// Whole ways to files tell names, too.
fn without_places(t: &str) -> String {
    t.split(' ').map(|w| if w.matches(['/', '\\']).count() > 1 { "[place]" } else { w }).collect::<Vec<_>>().join(" ")
}

impl Care {
    pub fn help(&self, home: &Home) -> Value {
        let mut t = String::new();
        let mut line = |k: &str, v: String| t.push_str(&format!("{k:<14}{v}\n"));
        line("LectusPlay", format!("Home {VERSION}"));
        line("System", format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
        line("Time", time(crate::keep::now()));
        line("Runs for", format!("{} minutes", self.began.elapsed().as_secs() / 60));
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        home.keep.devices().into_iter().for_each(|(_, d)| *kinds.entry(if d.app.is_empty() { d.kind } else { "other app".into() }).or_default() += 1);
        let many = |m: &BTreeMap<String, usize>| if m.is_empty() { "none".into() } else { m.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ") };
        line("Devices", many(&kinds));
        let (mut services, mut records): (BTreeMap<String, usize>, BTreeMap<String, usize>) = Default::default();
        home.keep.newer(0, &mut |k, _, v| {
            let Some(v) = v else { return };
            *records.entry(k.split('|').next().unwrap_or("").into()).or_default() += 1;
            if k.starts_with("service|") {
                // The kind is one of a few words, whatever a device wrote there.
                let kind = crate::records::Json::read(v).map(|j| j.str("type").to_string()).filter(|k| k.len() < 12 && k.bytes().all(|b| b.is_ascii_alphanumeric()));
                *services.entry(kind.unwrap_or("other".into())).or_default() += 1;
            }
        });
        records.retain(|k, _| k.len() < 12 && k.bytes().all(|b| b.is_ascii_lowercase()));
        line("Services", many(&services));
        line("Records", many(&records));
        line("Admins", home.keep.admins().len().to_string());
        if let Some(l) = home.library.get().and_then(|s| s.library()) {
            let f = l.folder_states();
            line("Library", format!("{} folders, {} not there, {} titles", f.len(), f.iter().filter(|f| !f.there).count(), f.iter().map(|f| f.count).sum::<usize>()));
            line("It does", without_places(&clean(&l.state().words)));
        }
        if let Some(r) = home.taped.get() {
            line("Recordings", format!("{} there, {} planned", r.recordings().len(), r.planned().len()));
        }
        for d in disks::list(home) {
            line("Disk", format!("{}: {} of {} GB free", d.place, d.free >> 30, d.all >> 30));
        }
        let l = copies::list(&self.folder());
        line("Backups", format!("{}, damaged {}", l.len(), l.iter().filter(|c| c["broken"] == true).count()));
        t.push_str("\nWhat happened, the newest first\n");
        for e in self.diary.all().iter().rev().take(500) {
            let _ = writeln!(t, "{}", entry(e));
        }
        json!({"name": format!("LectusPlay help {}.txt", super::watched::today()), "text": t})
    }
}
