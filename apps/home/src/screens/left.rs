//! The daily minutes and the time of the evening. A device looks at them itself (docs/home.md, "Admin"); on a screen that Home plays on, Home does.

use super::Home;
use crate::records::{Json, map, number};
use crate::web::watch::limit;
use jiff::civil::Date;
use jiff::{ToSpan, Zoned};
use std::sync::Mutex;

fn minutes(home: &Home, k: &str) -> i64 {
    home.keep.value(k).and_then(|v| Json::read(&v)).and_then(|v| v.int("min")).unwrap_or(0).clamp(0, 100_000)
}

/// What a device does: the daily minutes are about sitting in front of a screen, so listening counts none. The evening ends both.
#[derive(Clone, Copy, PartialEq)]
pub enum Does {
    Watches,
    Listens,
}

/// How many seconds somebody may still watch or listen, or nothing when nothing ends it. The same as `timeLeft` of the app.
pub fn left(home: &Home, who: &str, now: &Zoned, does: Does) -> Option<i64> {
    let (l, _) = limit(&home.keep, who);
    if l.is_empty() {
        return None;
    }
    // What cannot be read allows nothing.
    let Some(l) = Json::read(&l) else { return Some(0) };
    let today = now.date();
    let more = |d: Date| minutes(home, &format!("more|{who}|{d}"));
    let day = l.int("minutes").map(|m| {
        let (mut used, of) = (0, format!("used|{who}|{today}|"));
        home.keep.newer(0, &mut |k, _, v| {
            if let Some(v) = v.filter(|_| k.starts_with(&of)) {
                used += Json::read(v).and_then(|v| v.int("min")).unwrap_or(0).clamp(0, 100_000);
            }
        });
        (m.clamp(0, 100_000) + more(today) - used) * 60
    });
    let evening = l.str("until").split_once(':').and_then(|(h, m)| {
        let (h, m) = (h.parse::<i8>().ok()?, m.parse::<i8>().ok()?);
        // A day of watching begins at 06:00, so 00:30 belongs to the evening before.
        let e = today.checked_sub(i32::from(now.hour() < 6).days()).ok()?;
        let more = more(e) + if e == today { 0 } else { more(today) };
        let till = e.checked_add(i32::from(h < 6).days()).ok()?.to_datetime(jiff::civil::Time::new(h, m, 0, 0).ok()?);
        Some(now.duration_until(&till.to_zoned(now.time_zone().clone()).ok()?).as_secs() + more * 60)
    });
    [day.filter(|_| does == Does::Watches), evening].into_iter().flatten().min()
}

/// One more minute was watched. Home counts as a device of its own.
pub fn count(home: &Home, who: &str, now: &Zoned) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if home.keep.is_admin(who) {
        return;
    }
    let k = format!("used|{who}|{}|{}", now.date(), home.keep.id);
    let _ = home.keep.write(&[(k.clone(), map([("min", number(minutes(home, &k) + 1))]))]);
}

/// So many minutes more from now on. Nothing for somebody whom nothing ends.
pub fn give(home: &Home, who: &str, min: i64, now: &Zoned) -> Result<(), crate::keep::Why> {
    let Some(left) = left(home, who, now, Does::Watches) else { return Ok(()) };
    let k = format!("more|{who}|{}", now.date());
    let over = (-left).max(0).unsigned_abs().div_ceil(60) as i64;
    home.keep.write(&[(k.clone(), map([("min", number(minutes(home, &k) + min + over))]))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keep::Keep;
    use crate::records::text;

    #[test]
    fn minutes_and_the_evening() {
        let d = std::env::temp_dir().join(format!("lp-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let h = Home::new(Keep::open(&d, "x").unwrap(), None, &d);
        let set = |k: &str, v: &str| h.keep.write(&[(k.into(), Json::read(v).unwrap())]).unwrap();
        let at = |t: &str| t.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
        let left = |t: &str| left(&h, "7", &at(t), Does::Watches);
        let hears = |t: &str| super::left(&h, "7", &at(t), Does::Listens);
        set("person|0", "{\"name\":\"Mia\",\"admin\":true}");
        set("person|7", "{\"name\":\"Leo\"}");
        assert_eq!(left("2027-01-16T12:00:00"), None);
        set("limit|7", "{\"minutes\":60}");
        set("used|7|2027-01-16|tv", "{\"min\":20}");
        set("used|7|2027-01-16|phone", "{\"min\":25}");
        set("used|7|2027-01-15|phone", "{\"min\":60}");
        assert_eq!((left("2027-01-16T12:00:00"), left("2027-01-17T12:00:00"), left("2027-01-15T12:00:00")), (Some(900), Some(3600), Some(0)));
        count(&h, "7", &at("2027-01-16T12:00:00"));
        count(&h, "7", &at("2027-01-16T12:01:00"));
        set("more|7|2027-01-16", "{\"min\":10}");
        assert_eq!(left("2027-01-16T12:00:00"), Some(23 * 60));
        assert_eq!(hears("2027-01-16T12:00:00"), None, "music counts none");
        // Until half past eight, and again from six in the morning; what was given on that day moves it.
        set("limit|7", "{\"until\":\"20:30\"}");
        assert_eq!(
            (left("2027-01-17T20:00:00"), left("2027-01-17T21:00:00"), left("2027-01-18T05:59:00").map(|l| l < 0), left("2027-01-18T06:00:00")),
            (Some(1800), Some(-1800), Some(true), Some(52_200))
        );
        assert_eq!(left("2027-01-16T20:30:00"), Some(600));
        assert_eq!((hears("2027-01-16T20:30:00"), hears("2027-01-17T21:00:00")), (Some(600), Some(-1800)), "but the evening ends it");
        // After midnight it still belongs to the evening before.
        set("limit|7", "{\"until\":\"0:30\"}");
        assert_eq!((left("2027-01-20T23:30:00"), left("2027-01-21T00:15:00"), left("2027-01-21T01:00:00")), (Some(3600), Some(900), Some(-1800)));
        for bad in ["{\"until\":\"x\"}", "{\"until\":\"25:99\"}", "{\"until\":\":\"}"] {
            set("limit|7", bad);
            assert_eq!(left("2027-01-20T23:30:00"), None, "{bad}");
        }
        h.keep.write(&[("limit|7".into(), text("x"))]).unwrap();
        // Half an hour from now on, however long it has been over.
        set("limit|7", "{\"until\":\"20:30\"}");
        give(&h, "7", 30, &at("2027-01-22T21:10:30")).unwrap();
        assert_eq!(left("2027-01-22T21:10:30"), Some(30 * 60 + 30));
        count(&h, "0", &at("2027-01-16T12:00:00"));
        assert!(h.keep.value(&format!("used|0|2027-01-16|{}", h.keep.id)).is_none(), "the admin is not counted");
        drop(h);
        let _ = std::fs::remove_dir_all(&d);
    }
}
