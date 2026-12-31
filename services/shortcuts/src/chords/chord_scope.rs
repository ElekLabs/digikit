//! `ChordScope`: the page a chord belongs to, decided when the chord starts (docs/plans/shortcuts.md 8.6a). It keeps core/ui's answer (the page on top, its chords and its modal flag) from the press that
//! starts a chord until all its keys are up, so a stock view that the held key itself pushes (TRK, FUNC) cannot cover the page the chord was started on, and a page that opens while the key is held
//! does not take the chord over. The owner of the answer is the matcher's chord state; `decide` and `end` are the two verbs. All-zero bytes are the initial state (nothing decided).
use crate::page::TopPage;

#[derive(Clone, Copy)]
pub struct ChordScope {
    decided: bool,
    /// The page that was on top when the chord started; owner 0 (never a module's) says none was.
    page: TopPage,
}

impl ChordScope {
    pub const fn new() -> ChordScope {
        ChordScope {
            decided: false,
            page: TopPage::VACANT,
        }
    }

    /// The page the chord in progress was started on: `ask` is called only when no answer is kept (the first call of a chord) and its answer is kept; later calls repeat the kept answer.
    pub fn decide(&mut self, ask: impl FnOnce() -> Option<TopPage>) -> Option<TopPage> {
        if !self.decided {
            self.decided = true;
            self.page = ask().unwrap_or(TopPage::VACANT);
        }
        self.page()
    }

    /// What was on top; `None` when neither a module's page nor a question was at the start or no chord is in progress.
    pub fn page(&self) -> Option<TopPage> {
        (self.page.owner() != 0 || self.page.question()).then_some(self.page)
    }

    /// The chord is over (all its keys are up, or it starts again): the next `decide` asks.
    pub fn end(&mut self) {
        *self = ChordScope::new();
    }
}

impl Default for ChordScope {
    fn default() -> Self {
        Self::new()
    }
}
