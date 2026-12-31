//! Questions and answers as text: lists without names, as both sides know what stands where (types.rs).

pub use lectusplay_core::Json;

/// How the addresses of pictures leave Home: under a name that only Home can read.
pub struct Way<'a>(pub &'a dyn Fn(&str) -> String);
impl Way<'_> {
    pub fn picture(&self, url: &str) -> String {
        if url.starts_with("http") { (self.0)(url) } else { String::new() }
    }
}

/// An address of a picture, or several.
pub trait Pictured {
    fn seen(&self, way: &Way) -> Self;
}
impl Pictured for String {
    fn seen(&self, way: &Way) -> String {
        way.picture(self)
    }
}
impl Pictured for Vec<String> {
    fn seen(&self, way: &Way) -> Vec<String> {
        self.iter().map(|u| way.picture(u)).filter(|u| !u.is_empty()).collect()
    }
}

pub trait Put {
    fn put(&self, to: &mut String, way: &Way);
}
macro_rules! plain {
    ($($t:ty)*) => { $(impl Put for $t {
        fn put(&self, to: &mut String, _: &Way) {
            to.push_str(&self.to_string());
        }
    })* };
}
plain!(bool u8 u16 u32 i32 i64 usize);
impl Put for f32 {
    fn put(&self, to: &mut String, _: &Way) {
        to.push_str(&if self.is_finite() { self.to_string() } else { "0".into() });
    }
}
impl Put for str {
    fn put(&self, to: &mut String, _: &Way) {
        to.push('"');
        let mut from = 0;
        for (i, b) in self.bytes().enumerate() {
            if b >= b' ' && b != b'"' && b != b'\\' {
                continue;
            }
            to.push_str(&self[from..i]);
            to.push_str(&format!("\\u{b:04x}"));
            from = i + 1;
        }
        to.push_str(&self[from..]);
        to.push('"');
    }
}
impl Put for String {
    fn put(&self, to: &mut String, way: &Way) {
        self.as_str().put(to, way);
    }
}
impl Put for () {
    fn put(&self, to: &mut String, _: &Way) {
        to.push_str("null");
    }
}
impl<T: Put> Put for Option<T> {
    fn put(&self, to: &mut String, way: &Way) {
        match self {
            Some(x) => x.put(to, way),
            None => to.push_str("null"),
        }
    }
}
impl<T: Put> Put for Vec<T> {
    fn put(&self, to: &mut String, way: &Way) {
        to.push('[');
        for (i, x) in self.iter().enumerate() {
            if i > 0 {
                to.push(',');
            }
            x.put(to, way);
        }
        to.push(']');
    }
}
impl<A: Put, B: Put> Put for (A, B) {
    fn put(&self, to: &mut String, way: &Way) {
        to.push('[');
        self.0.put(to, way);
        to.push(',');
        self.1.put(to, way);
        to.push(']');
    }
}

pub trait From: Sized {
    fn from(j: &Json) -> Option<Self>;
}
macro_rules! numbers {
    ($($t:ty)*) => { $(impl From for $t {
        fn from(j: &Json) -> Option<$t> {
            if let Json::Number(n) = j { n.parse().ok() } else { None }
        }
    })* };
}
numbers!(u8 u16 u32 i32 i64 f32);
impl From for bool {
    fn from(j: &Json) -> Option<bool> {
        if let Json::Bool(b) = j { Some(*b) } else { None }
    }
}
impl From for String {
    fn from(j: &Json) -> Option<String> {
        if let Json::Text(s) = j { Some(s.clone()) } else { None }
    }
}
impl<T: From> From for Option<T> {
    fn from(j: &Json) -> Option<Option<T>> {
        if matches!(j, Json::Null) { Some(None) } else { T::from(j).map(Some) }
    }
}
/// More than this many things at once are nothing an app asks for.
const MOST: usize = 20_000;
impl<T: From> From for Vec<T> {
    fn from(j: &Json) -> Option<Vec<T>> {
        if let Json::List(l) = j { (l.len() <= MOST).then(|| l.iter().map(T::from).collect())? } else { None }
    }
}

/// What was given with a question, one after the other.
pub struct Given<'a>(std::slice::Iter<'a, Json>);
impl<'a> Given<'a> {
    pub fn new(l: &'a [Json]) -> Given<'a> {
        Given(l.iter())
    }
    pub fn next<T: From>(&mut self) -> Result<T, String> {
        self.0.next().and_then(T::from).ok_or_else(|| "bad".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_and_back() {
        let way = Way(&|u| format!("<{}>", u.len()));
        let mut s = String::new();
        (vec!["a\"\\\n\u{1}é".to_string()], Some(1.5f32)).put(&mut s, &way);
        assert_eq!(s, "[[\"a\\u0022\\u005c\\u000a\\u0001é\"],1.5]");
        let j = Json::read(&s).unwrap();
        let Json::List(l) = &j else { panic!() };
        assert_eq!(<Vec<String> as From>::from(&l[0]).unwrap(), ["a\"\\\n\u{1}é"]);
        assert_eq!((way.picture("http://a/b"), way.picture("file:/etc/passwd"), way.picture("")), ("<10>".into(), String::new(), String::new()));
        assert!(Given::new(&[]).next::<bool>().is_err() && Given::new(l).next::<Vec<u8>>().is_err());
    }
}
