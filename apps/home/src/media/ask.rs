//! A question taken apart: what stands behind the "?", the body, and the little that is needed of dates.

use serde_json::{Map, Value};
use std::collections::HashMap;

pub const TICKS: i64 = 10_000_000;

/// "a%20b+c" as it was meant.
pub fn plain(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |b: Option<&u8>| b.and_then(|b| (*b as char).to_digit(16));
        match (b[i], hex(b.get(i + 1)), hex(b.get(i + 2))) {
            (b'%', Some(x), Some(y)) => {
                o.push((x * 16 + y) as u8);
                i += 2;
            }
            (b'+', ..) => o.push(b' '),
            (c, ..) => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}
/// For an address.
pub fn safe(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// What stands behind the "?". Big and small letters in the names are the same; a name may come several times.
#[derive(Clone, Default)]
pub struct Q(HashMap<String, Vec<String>>);
impl Q {
    pub fn of(query: &str) -> Q {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        for p in query.split('&').take(400).filter(|p| !p.is_empty()) {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            // Some send "ids[]".
            m.entry(plain(k).trim_end_matches("[]").to_lowercase()).or_default().push(plain(v));
        }
        Q(m)
    }
    /// The same question with one thing said otherwise.
    pub fn with(&self, k: &str, v: &str) -> Q {
        let mut q = self.clone();
        q.0.insert(k.into(), vec![v.into()]);
        q
    }
    pub fn without(&self, l: &[&str]) -> Q {
        let mut q = self.clone();
        q.0.retain(|k, _| !l.contains(&k.as_str()));
        q
    }
    /// The first that is not empty. `k` in small letters.
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k)?.iter().map(|v| v.trim()).find(|v| !v.is_empty())
    }
    /// All of them, also those in one text with commas between them.
    pub fn list(&self, k: &str) -> Vec<String> {
        self.split(k, &[','])
    }
    /// Names may have commas in them: these come with a "|" between them.
    pub fn names(&self, k: &str) -> Vec<String> {
        self.split(k, &['|'])
    }
    fn split(&self, k: &str, by: &[char]) -> Vec<String> {
        self.0.get(k).into_iter().flatten().flat_map(|v| v.split(by)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect()
    }
    /// The same in small letters.
    pub fn small(&self, k: &str) -> Vec<String> {
        self.list(k).iter().map(|v| v.to_lowercase()).collect()
    }
    pub fn int(&self, k: &str) -> Option<i64> {
        self.get(k)?.parse().ok()
    }
    pub fn float(&self, k: &str) -> Option<f64> {
        self.get(k)?.parse().ok().filter(|n: &f64| n.is_finite())
    }
    pub fn size(&self, k: &str) -> Option<usize> {
        self.int(k).and_then(|n| n.try_into().ok())
    }
    pub fn yes(&self, k: &str) -> Option<bool> {
        match self.get(k)?.to_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        }
    }
}

/// A field of a body: Jellyfin takes its name with big or small letters.
pub fn field<'a>(j: &'a Value, k: &str) -> &'a Value {
    match j {
        Value::Object(m) => m.get(k).or_else(|| m.iter().find(|x| x.0.eq_ignore_ascii_case(k)).map(|x| x.1)).unwrap_or(&Value::Null),
        _ => &Value::Null,
    }
}
pub fn word<'a>(j: &'a Value, k: &str) -> &'a str {
    field(j, k).as_str().unwrap_or("")
}
pub fn int(j: &Value, k: &str) -> Option<i64> {
    let v = field(j, k);
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str()?.trim().parse().ok())
}
pub fn yes(j: &Value, k: &str) -> Option<bool> {
    let v = field(j, k);
    v.as_bool().or_else(|| v.as_str()?.to_lowercase().parse().ok())
}
/// A list, or one text with commas.
pub fn words(j: &Value, k: &str) -> Vec<String> {
    match field(j, k) {
        Value::Array(l) => l.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect(),
        Value::String(s) => s.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        _ => vec![],
    }
}

/// An object in the making: what is not known is left out, as Jellyfin does.
#[derive(Default)]
pub struct Made(pub Map<String, Value>);
impl Made {
    pub fn put(&mut self, k: &str, v: impl Into<Value>) -> &mut Made {
        self.0.insert(k.into(), v.into());
        self
    }
    pub fn some<T: Into<Value>>(&mut self, k: &str, v: Option<T>) -> &mut Made {
        if let Some(v) = v {
            self.put(k, v);
        }
        self
    }
    /// Unless it is empty.
    pub fn word(&mut self, k: &str, v: &str) -> &mut Made {
        self.some(k, Some(v).filter(|v| !v.is_empty()))
    }
    pub fn done(&mut self) -> Value {
        Value::Object(std::mem::take(&mut self.0))
    }
}

/// Days since 1970 of a day, in years that begin in March.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + d - 1 - 719_468
}
/// "2026-12-28T20:15:00.0000000Z", of milliseconds since 1970.
pub fn iso(ms: i64) -> String {
    let ms = ms.clamp(0, 253_402_300_799_999);
    let (day, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + (m <= 2) as i64;
    let s = rest / 1000;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}0000Z", s / 3600, s / 60 % 60, s % 60, rest % 1000)
}
/// Milliseconds since 1970 of "2026-12-28T20:15:00Z", "2026-12-28" and "20261228201500"; a place on the world is not looked at.
pub fn when(s: &str) -> Option<i64> {
    let d: Vec<u8> = s.split(['.', '+', 'Z', 'z']).next()?.bytes().filter(u8::is_ascii_digit).collect();
    let n = |a: usize, b: usize| d.get(a..b).map_or(0, |x| x.iter().fold(0i64, |n, b| n * 10 + (b - b'0') as i64));
    let (y, m, day) = (n(0, 4), n(4, 6), n(6, 8));
    (d.len() >= 8 && (1..=12).contains(&m) && (1..=31).contains(&day)).then(|| ((days(y, m, day) * 24 + n(8, 10)) * 3600 + n(10, 12) * 60 + n(12, 14)) * 1000)
}
/// "1927-01-10" as a moment in an answer.
pub fn moment(date: &str) -> Option<String> {
    let d = date.get(..10).unwrap_or(date);
    let d = if d.len() == 4 { format!("{d}-01-01") } else { d.into() };
    when(&d).filter(|_| d.len() == 10).map(|_| format!("{d}T00:00:00.0000000Z"))
}

/// A number as it is compared: without hyphens, small.
pub fn id(s: &str) -> String {
    if s.contains('-') && s.len() == 36 || s.bytes().any(|b| b.is_ascii_uppercase()) { s.replace('-', "").to_lowercase() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions() {
        let q = Q::of("IncludeItemTypes=Movie,Series&includeItemTypes=Episode&SearchTerm=a%20b%C3%A9+c&Limit=5&Recursive=TRUE&genres=Sci-Fi, old|Drama&x&bad=%zz&ids[]=1");
        assert_eq!(q.list("includeitemtypes"), ["Movie", "Series", "Episode"]);
        assert_eq!((q.get("searchterm"), q.int("limit"), q.yes("recursive"), q.get("x"), q.get("bad")), (Some("a bé c"), Some(5), Some(true), None, Some("%zz")));
        assert_eq!((q.names("genres"), q.list("ids")), (vec!["Sci-Fi, old".to_string(), "Drama".into()], vec!["1".to_string()]));
        assert_eq!(plain(&safe("é &/+%")), "é &/+%");
        let j: Value = serde_json::from_str(r#"{"username":"a","PositionTicks":"12","IsPaused":true,"PlayableMediaTypes":"Audio, Video"}"#).unwrap();
        assert_eq!((word(&j, "Username"), int(&j, "positionTicks"), yes(&j, "ispaused"), words(&j, "PlayableMediaTypes").len()), ("a", Some(12), Some(true), 2));
    }

    #[test]
    fn dates() {
        for (s, ms) in [
            ("1970-01-01T00:00:00.0000000Z", 0),
            ("2026-12-28T20:15:00.0000000Z", 1_798_488_900_000),
            ("2000-02-29T23:59:59.0000000Z", 951_868_799_000),
            ("2024-03-01T00:00:00.0000000Z", 1_709_251_200_000),
        ] {
            assert_eq!((iso(ms).as_str(), when(s)), (s, Some(ms)));
        }
        assert_eq!((when("20261228201500"), when("2026-12"), when("x"), when("2026-13-01")), (Some(1_798_488_900_000), None, None, None));
        assert_eq!((moment("1927-01-10").as_deref(), moment("1927").as_deref(), moment("soon")), (Some("1927-01-10T00:00:00.0000000Z"), Some("1927-01-01T00:00:00.0000000Z"), None));
        iso(i64::MAX);
        iso(i64::MIN);
    }
}
