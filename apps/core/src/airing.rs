//! Looking for what channels show, now and later.

use crate::catalog::natural;
use crate::search::{Hit, search_score};
use crate::words::split;
use crate::{Kind, Programme};

/// Programmes with these words in their title that are on after `from` and begin before `to`: each channel's next one of that title, the soonest first.
/// `guide` gives one channel after the other, its programmes in order. Stops, with nothing, as soon as `stop` says so.
pub fn find_airings<'a, K: Copy>(guide: impl IntoIterator<Item = (K, &'a [Programme])>, text: &str, from: i64, to: i64, most: usize, stop: &dyn Fn() -> bool) -> Vec<(K, &'a Programme)> {
    let q = split(text);
    let mut l: Vec<(K, &Programme)> = Vec::new();
    if q.is_empty() {
        return l;
    }
    for (channel, programmes) in guide {
        if stop() {
            return Vec::new();
        }
        let first = programmes.partition_point(|p| p.stop <= from);
        let mine = l.len();
        for p in programmes[first..].iter().take_while(|p| p.start < to) {
            if may_have(&p.title, &q) && search_score(text, &p.title) > 0.0 && !l[mine..].iter().any(|x| x.1.title == p.title) {
                l.push((channel, p));
            }
        }
    }
    l.sort_by_key(|x| x.1.start);
    l.truncate(most);
    l
}

/// A quick look that leaves out most titles. A title with an apostrophe, a hyphen or other letters is looked at properly.
fn may_have(title: &str, q: &[String]) -> bool {
    let t = title.as_bytes();
    let last = &q[q.len() - 1];
    !title.is_ascii() || t.iter().any(|b| b"'-.".contains(b)) || !last.is_ascii() || t.windows(last.len()).any(|w| w.eq_ignore_ascii_case(last.as_bytes()))
}

/// Channels that answer equally well go by name, with their numbers as numbers.
pub fn order_channels(hits: &mut [Hit]) {
    for l in hits.chunk_by_mut(|a, b| a.level == b.level && a.title.kind == Kind::Live && b.title.kind == Kind::Live) {
        l.sort_by(|a, b| natural(&a.title.name).cmp(&natural(&b.title.name)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(title: &str, start: i64) -> Programme {
        Programme { channel: String::new(), start, stop: start + 10, title: title.into(), text: None }
    }

    #[test]
    fn now_and_later() {
        let a = [p("Harbour News", 0), p("Harbour News", 10), p("Keeper's Tale", 20), p("harbour news", 30), p("Harbour News", 40)];
        let b = [p("The Harbour", 5), p("Été à la harbour", 15), p("Harbour, too late", 90)];
        let g = || [(1, &a[..]), (2, &b[..])];
        let find = |q: &str| find_airings(g(), q, 12, 80, 9, &|| false).into_iter().map(|(c, p)| (c, p.title.as_str(), p.start)).collect::<Vec<_>>();
        // What is over is left out, the same title comes once for each channel, and the soonest is first.
        assert_eq!(find("harb"), [(2, "The Harbour", 5), (1, "Harbour News", 10), (2, "Été à la harbour", 15), (1, "harbour news", 30)]);
        assert_eq!(find("harbour ne").len(), 2);
        assert_eq!((find("keeper"), find("keepers ta")), (vec![(1, "Keeper's Tale", 20)], vec![(1, "Keeper's Tale", 20)]));
        assert_eq!(find("ete").len(), 1);
        assert!(find("").is_empty() && find("arbour").is_empty());
        assert_eq!(find_airings(g(), "harb", 12, 80, 2, &|| false).len(), 2);
        assert!(find_airings(g(), "harb", 12, 80, 9, &|| true).is_empty());
    }

    #[test]
    fn many() {
        let l: Vec<Programme> = (0..200_000).map(|i| p(if i % 1000 == 0 { "The Keeper's Harbour" } else { "Morning on the river, part two" }, i)).collect();
        let t = std::time::Instant::now();
        let n = find_airings(l.chunks(100).enumerate(), "harb", 0, i64::MAX, 60, &|| false).len();
        println!("200,000 programmes in {:?}", t.elapsed());
        assert_eq!(n, 60);
    }
}
