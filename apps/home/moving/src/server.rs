//! What all three kinds of server are asked for.

use crate::ask::No;
use crate::theirs::*;

/// What is read for one person, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Seen,
    Places,
    Loved,
    Channels,
    /// Those with a thumb up or down, beside the stars of what was seen.
    Rated,
    /// Everything at once (Plex, the owner).
    All,
    /// Only what was seen and when (Plex, everybody else).
    History,
    Lists,
}

/// Every list comes page by page: `at` is 0 or the `next` of the page before.
pub(crate) trait Server: Send + Sync {
    fn kind(&self) -> Kind;
    /// What it calls itself, when it only says so after signing in.
    fn name(&self) -> Option<String> {
        None
    }
    /// Everybody there. `count` asks also how much they have seen, which takes two questions for each.
    fn people(&self, count: bool) -> Result<Vec<Person>, No>;
    /// Whether this person is still there.
    fn there(&self, who: &str) -> Result<bool, No>;
    fn folders(&self) -> Result<Vec<Shelves>, No>;
    fn steps(&self, p: &Person) -> &'static [Step];
    fn shows(&self, at: u64) -> Result<Page<Theirs>, No>;
    fn page(&self, step: Step, who: &str, at: u64) -> Result<Page<Theirs>, No>;
    /// The sizes of the files of these titles, where a page does not have them.
    fn sizes(&self, _ids: &[&str]) -> Result<Vec<(String, u64)>, No> {
        Ok(vec![])
    }
    fn playlists(&self, who: &str, at: u64) -> Result<Page<Bunch>, No>;
    fn in_playlist(&self, who: &str, id: &str, at: u64) -> Result<Page<Theirs>, No>;
    fn collections(&self, at: u64) -> Result<Page<Bunch>, No>;
    fn in_collection(&self, id: &str, at: u64) -> Result<Page<Theirs>, No>;
    /// What somebody wrote or chose there by hand.
    fn changed(&self, at: u64) -> Result<Page<Changed>, No>;
    /// Of a title, a collection, or with `person` of somebody.
    fn picture(&self, id: &str, person: bool) -> Result<Vec<u8>, No>;
    /// What can never be brought from there, in plain sentences.
    fn cannot(&self) -> &'static [&'static str];
    fn stop_with(&self, c: lectusplay_core::Cancel);
    /// Gives a token back that was made for this.
    fn leave(&self);
}

/// Several lists after one another as one: the number of the list is above the place in it.
pub(crate) const LIST: u64 = 1 << 40;
pub(crate) fn chained<T>(at: u64, lists: usize, ask: impl FnOnce(usize, u64) -> Result<Page<T>, No>) -> Result<Page<T>, No> {
    let (n, from) = ((at / LIST) as usize, at % LIST);
    if n >= lists {
        return Ok(Page::default());
    }
    let mut p = ask(n, from)?;
    p.next = match p.next {
        Some(x) => Some(n as u64 * LIST + x),
        None => (n + 1 < lists).then_some((n as u64 + 1) * LIST),
    };
    p.share = (n as f32 + p.share) / lists as f32;
    Ok(p)
}
