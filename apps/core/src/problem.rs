//! What can go wrong, in words for the viewer. A login is never part of them.

/// What kind of problem it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    /// The service does not take this login.
    Login,
    /// The subscription has ended.
    Expired,
    /// The service cannot be reached, or does not answer as one should.
    Server,
    /// The app asked to stop.
    Cancelled,
}

/// Something the viewer can act on, already in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub kind: ProblemKind,
    pub words: String,
    /// The same in a word or two, for beside an address.
    pub brief: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.words)
    }
}
impl std::error::Error for Problem {}

impl Problem {
    pub(crate) fn new(kind: ProblemKind, words: impl Into<String>, brief: impl Into<String>) -> Problem {
        Problem { kind, words: words.into(), brief: brief.into() }
    }
    pub fn server(words: impl Into<String>, brief: impl Into<String>) -> Problem {
        Problem::new(ProblemKind::Server, words, brief)
    }
    pub(crate) fn cancelled() -> Problem {
        Problem::new(ProblemKind::Cancelled, "Stopped.", "Stopped")
    }
    pub(crate) fn no_channels() -> Problem {
        Problem::server("No channels in that link. Check that it opens a playlist (M3U).", "No channels")
    }
    pub(crate) fn not_a_guide() -> Problem {
        Problem::server("That address did not send a TV guide.", "No guide")
    }
}
