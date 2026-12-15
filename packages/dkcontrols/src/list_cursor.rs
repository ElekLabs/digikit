use crate::{Control, ControlEvent, KnobMotion, ListAction, TurnCurve, TurnStep};

/// Level-encoder counts for one row (finding 202 section 2: the filter class E of finding 201).
pub const COUNTS_PER_ROW: i32 = 6;

/// The push multiplier of the level encoder in a list.
const PUSH_FACTOR: i32 = 8;

/// The most rows the encoder position can hold (the halfword the knob motion keeps).
const MAX_ROWS: usize = 5000;

/// The selection and scroll window of a list or menu, as the stock key handler keeps them (finding 202 section 2). Owns the selection, the top of the window and the
/// level encoder's position inside a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListCursor {
    count: usize,
    visible: usize,
    sens: i32,
    selected: usize,
    top: usize,
    position: i32,
    motion: KnobMotion,
}

impl ListCursor {
    /// A cursor on row 0 of `count` rows with `visible` rows on screen. `sens` is the item sensitivity (16 in stock): FUNC + LEFT/RIGHT adjusts by half of it.
    pub fn new(count: usize, visible: usize, sens: i32) -> ListCursor {
        ListCursor {
            count: count.min(MAX_ROWS),
            visible: visible.max(1),
            sens,
            selected: 0,
            top: 0,
            position: 0,
            motion: KnobMotion::new(),
        }
    }

    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// The first visible row.
    pub const fn top(&self) -> usize {
        self.top
    }

    pub const fn count(&self) -> usize {
        self.count
    }

    /// The row count changed: keep the selection in range.
    pub fn set_count(&mut self, count: usize) {
        self.count = count.min(MAX_ROWS);
        self.select(self.selected);
    }

    /// Select `row` (clamped) and bring it into the window.
    pub fn select(&mut self, row: usize) {
        self.selected = row.min(self.count.saturating_sub(1));
        self.position = self.selected as i32 * COUNTS_PER_ROW;
        self.scroll();
    }

    /// Cursor-edge scroll, step 1: the window moves only when the selection leaves it. The stock rule (finding 202 section 2); the selection on re-entry is the
    /// opener's **[O]**.
    fn scroll(&mut self) {
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + self.visible {
            self.top = self.selected + 1 - self.visible;
        }
    }

    fn step(&mut self, down: bool, rows: usize) -> ListAction {
        let last = self.count.saturating_sub(1);
        let next = if down {
            self.selected.saturating_add(rows).min(last)
        } else {
            self.selected.saturating_sub(rows)
        };
        self.finish(next)
    }

    fn finish(&mut self, next: usize) -> ListAction {
        if next == self.selected {
            return ListAction::Consumed;
        }
        self.select(next);
        ListAction::Moved
    }

    /// The level encoder: `counts` (x8 pushed) through the knob motion, 1 raw unit per count over a value of `row * 6 + sub`, so 6 counts make a row and the ends stop.
    fn turn(&mut self, counts: i32, coarse: bool) -> ListAction {
        let part = TurnStep::new(256, 1, 1);
        let curve = TurnCurve::new(false, false, part, part);
        let max = self.count.saturating_sub(1) as i32 * COUNTS_PER_ROW;
        self.position = self
            .motion
            .turn(&curve, counts, coarse, self.position, 0, max);
        self.finish((self.position / COUNTS_PER_ROW) as usize)
    }

    /// Apply one event.
    pub fn handle(&mut self, event: &ControlEvent) -> ListAction {
        match event.control() {
            Control::Up | Control::Down if event.down() => {
                let rows = if event.func() { self.visible } else { 1 };
                self.step(event.control() == Control::Down, rows)
            }
            Control::Left | Control::Right if event.down() => {
                let amount = if event.func() { self.sens / 2 } else { 1 };
                ListAction::Adjusted(if event.control() == Control::Left {
                    -amount
                } else {
                    amount
                })
            }
            Control::Yes | Control::LevelPush if event.tap() && self.count > 0 => {
                ListAction::Picked(self.selected)
            }
            Control::No if event.tap() => ListAction::Back,
            Control::EncoderClick(_) => ListAction::Consumed,
            Control::Level => {
                let factor = if event.pushed() { PUSH_FACTOR } else { 1 };
                self.turn(event.delta().saturating_mul(factor), event.coarse())
            }
            _ => ListAction::Unhandled,
        }
    }
}

#[cfg(test)]
mod tests;
