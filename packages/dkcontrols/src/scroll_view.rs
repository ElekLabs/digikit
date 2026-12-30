use crate::{Chord, Control, ControlEvent, KnobMotion, ScrollAction, TurnCurve};

/// A read-only page taller than the screen: the first row shown (`top`), the rows in all (`count`) and the rows the screen holds (`fit`). Unlike a [`ListCursor`](crate::ListCursor)
/// it has no selection: each step moves the page, from the first press, and the page rests with its last row at the bottom. UP and DOWN move it a row, with FUNC a page (`fit` rows),
/// the level encoder by the list's turn feel (the knob's [`KnobMotion`]), NO closes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollView {
    count: usize,
    fit: usize,
    top: usize,
    motion: KnobMotion,
}

impl Default for ScrollView {
    fn default() -> ScrollView {
        ScrollView::new()
    }
}

impl ScrollView {
    /// The chords this behaviour acts on (design-system.md section 15): every event of the keys it takes, so the repeats and the release of a press are its own.
    pub const CHORDS: &'static [Chord] = &[
        Chord::new(Control::Up, 0, 0),
        Chord::new(Control::Down, 0, 0),
        Chord::new(Control::No, 0, 0),
        Chord::new(Control::Level, 0, 0),
    ];

    /// An empty page at its top. The knob turns by the stock list feel ([`TurnCurve::stock_list`]), the view's one choice: a screen and its story cannot differ.
    pub fn new() -> ScrollView {
        ScrollView {
            count: 0,
            fit: 1,
            top: 0,
            motion: KnobMotion::new(),
        }
    }

    /// The content is `count` rows and the screen holds `fit` of them (at least one). The top stays where it was, kept valid: a shrunk page or a taller screen never leaves it past the
    /// last position. Safe to call on every draw.
    pub fn set_content(&mut self, count: usize, fit: usize) {
        self.count = count.min(i32::MAX as usize);
        self.fit = fit.max(1);
        self.top = self.top.min(self.last_top());
    }

    /// Back to the first row.
    pub fn to_top(&mut self) {
        self.top = 0;
    }

    pub const fn top(&self) -> usize {
        self.top
    }

    pub const fn count(&self) -> usize {
        self.count
    }

    pub const fn fit(&self) -> usize {
        self.fit
    }

    /// The rows on screen: `top .. top + fit`, cut at the last row.
    pub fn visible(&self) -> core::ops::Range<usize> {
        self.top..(self.top + self.fit).min(self.count)
    }

    /// The highest value of the top: the content less one screen, 0 for content that fits.
    fn last_top(&self) -> usize {
        self.count.saturating_sub(self.fit)
    }

    /// Moves the page by `rows` (negative up), clamped at both ends. Returns whether it moved.
    pub fn step(&mut self, rows: i32) -> bool {
        let target = (self.top as i64 + rows as i64).clamp(0, self.last_top() as i64) as usize;
        let moved = target != self.top;
        self.top = target;
        moved
    }

    /// Moves the page by a screen: `fit` rows.
    pub fn page(&mut self, down: bool) -> bool {
        let rows = self.fit as i32;
        self.step(if down { rows } else { -rows })
    }

    fn outcome(moved: bool) -> ScrollAction {
        if moved {
            ScrollAction::Moved
        } else {
            ScrollAction::Consumed
        }
    }

    /// Apply one event at the block clock reading `now` (`dk_time_blocks`).
    pub fn handle(&mut self, now: u32, event: &ControlEvent) -> ScrollAction {
        // Compares, not a `match` over the keys: a dense match compiles to a jump table, which the ColdFire image check refuses.
        let control = event.control();
        if (control == Control::Up || control == Control::Down) && event.down() {
            let down = control == Control::Down;
            let moved = if event.func() {
                self.page(down)
            } else {
                self.step(if down { 1 } else { -1 })
            };
            Self::outcome(moved)
        } else if control == Control::No && event.tap() {
            ScrollAction::Back
        } else if control == Control::Up || control == Control::Down || control == Control::No {
            // the repeats and the release of a key taken on its press are consumed with it
            ScrollAction::Consumed
        } else if control == Control::Level {
            let top = self.motion.turn(
                now,
                &TurnCurve::stock_list(),
                event.delta(),
                event.pushed(),
                self.top as i32,
                0..=self.last_top() as i32,
            );
            Self::outcome(self.step(top - self.top as i32))
        } else {
            ScrollAction::Unhandled
        }
    }
}

#[cfg(test)]
mod tests;
