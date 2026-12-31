//! `ChordScope`: the page a chord belongs to, decided when the chord starts (docs/plans/shortcuts.md 8.6a). It keeps core/ui's answer (the page on top, its chords and its modal flag) from the press that
//! starts a chord until all its keys are up, so a stock view that the held key itself pushes (TRK, FUNC) cannot cover the page the chord was started on, and a page that opens while the key is held
//! does not take the chord over. The owner of the answer is the matcher's chord state; `decide` and `end` are the two verbs. All-zero bytes are the initial state (nothing decided).
use crate::page::OnTop;

#[derive(Clone, Copy)]
pub struct ChordScope {
    decided: bool,
    /// What was on top when the chord started; `Other` while none is in progress.
    top: OnTop,
}

impl ChordScope {
    pub const fn new() -> ChordScope {
        ChordScope {
            decided: false,
            top: OnTop::Other,
        }
    }

    /// What was on top when the chord in progress was started: `ask` is called only when no answer is kept (the first call of a chord) and its answer is kept; later calls repeat the kept answer.
    pub fn decide(&mut self, ask: impl FnOnce() -> OnTop) -> OnTop {
        if !self.decided {
            self.decided = true;
            self.top = ask();
        }
        self.top
    }

    /// The kept answer.
    pub fn top(&self) -> OnTop {
        self.top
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
