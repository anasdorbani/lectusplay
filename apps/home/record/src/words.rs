//! Sentences for people, and times as the clock on their wall shows them.

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};

pub fn zone(name: &str) -> TimeZone {
    if name.is_empty() { TimeZone::system() } else { TimeZone::get(name).unwrap_or_else(|_| TimeZone::system()) }
}
pub fn known(name: &str) -> bool {
    TimeZone::get(name).is_ok()
}
pub fn local(t: i64, zone: &TimeZone) -> Zoned {
    Timestamp::from_millisecond(t).unwrap_or(Timestamp::UNIX_EPOCH).to_zoned(zone.clone())
}

/// "Friday, 21:00", and what is further away "Friday 8 January, 21:00".
pub fn at(t: i64, now: i64, zone: &TimeZone) -> String {
    let z = local(t, zone);
    let near = (t - now).abs() < 6 * 86_400_000;
    z.strftime(if near { "%A, %H:%M" } else { "%A %-d %B, %H:%M" }).to_string()
}
/// "2026-12-31", "21.40"
pub fn date(t: i64, zone: &TimeZone) -> String {
    local(t, zone).strftime("%Y-%m-%d").to_string()
}
pub fn hour(t: i64, zone: &TimeZone) -> String {
    local(t, zone).strftime("%H.%M").to_string()
}

pub fn count(n: usize) -> String {
    let l = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    l.get(n).map_or_else(|| n.to_string(), |s| s.to_string())
}
pub fn large(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// The next times on some days of the week (1 is Monday, 2 Tuesday, 4 Wednesday, ...) at the hours of `start` and `stop`, from `from` on. The clock on the wall counts, also when summer time begins or ends.
pub fn weekly(start: i64, stop: i64, week: u8, from: i64, days: i32, zone: &TimeZone) -> Vec<(i64, i64)> {
    let (first, last) = (local(start, zone), local(stop, zone));
    let over = first.date().until(last.date()).map_or(0, |s| s.get_days());
    let mut l = vec![];
    let begin = local(from.max(start), zone).date();
    for i in -1..days {
        let Ok(d) = begin.checked_add(i.days()) else { break };
        if week >> (d.weekday().to_monday_zero_offset() as u32) & 1 == 0 {
            continue;
        }
        let at = |d: jiff::civil::Date, t: &Zoned| d.to_datetime(t.time()).to_zoned(zone.clone()).map(|z| z.timestamp().as_millisecond());
        if let (Ok(a), Ok(b)) = (at(d, &first), d.checked_add(over.days()).and_then(|d| at(d, &last)))
            && a >= start
            && b > from
            && b > a
        {
            l.push((a, b));
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        let z = zone("Europe/Paris");
        let now = crate::guide::day("2026-12-31").unwrap();
        assert_eq!(at(now + 20 * 3_600_000, now, &z), "Thursday, 21:00");
        assert_eq!(at(now + 8 * 86_400_000, now, &z), "Friday 8 January, 01:00");
        assert_eq!((large(&count(3)), count(12)), ("Three".into(), "12".into()));
        assert!(!at(i64::MAX, now, &z).is_empty());
    }

    #[test]
    fn summer_time_begins() {
        // On 28 March 2027 the clocks in Paris go from 2 to 3.
        let z = zone("Europe/Paris");
        let start = crate::guide::day("2027-03-26").unwrap() + 18 * 3_600_000; // Friday, 19:00 there
        let l = weekly(start, start + 1_800_000, 127, start, 4, &z);
        let hours: Vec<String> = l.iter().map(|x| at(x.0, start, &z)).collect();
        assert_eq!(hours, ["Friday, 19:00", "Saturday, 19:00", "Sunday, 19:00", "Monday, 19:00"]);
        assert_eq!(l[2].0 - l[1].0, 23 * 3_600_000);
        assert!(l.iter().all(|x| x.1 - x.0 == 1_800_000));
        // Over midnight, only on Saturdays.
        let late = start + 4 * 3_600_000 + 1_800_000;
        let l = weekly(late, late + 3_600_000, 32, late, 14, &z);
        assert_eq!(l.iter().map(|x| at(x.0, late, &z)).collect::<Vec<_>>(), ["Saturday, 23:30", "Saturday 3 April, 23:30"]);
        assert_eq!(l[0].1 - l[0].0, 3_600_000);
    }
}
