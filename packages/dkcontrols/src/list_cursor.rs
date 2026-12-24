use crate::{checked_chords, Chord, Control, ControlEvent, KnobMotion, ListAction, TurnCurve};

/// The selection and scroll window of a list or menu, as the stock key handler keeps them (finding 202 section 2). Owns the selection, the top of the window and the
/// level encoder's [`KnobMotion`]. The selection is the value the stock filter turns: the caller supplies the curve (the stock list encoder is class E of finding 201: 6 counts
/// per row, the lockout on, a dead zone of 8 counts from rest; a pushed event is its coarse event: the curve's coarse step and coarse multiplier, 8 in a list, and a velocity reset).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListCursor {
    count: usize,
    visible: usize,
    sens: i32,
    selected: usize,
    top: usize,
    curve: TurnCurve,
    motion: KnobMotion,
}

impl ListCursor {
    /// The chords this behaviour acts on (the contract of design-system.md section 15; a test walks the key space against it): every event of a key it takes, so the repeats and
    /// the release of a press are its own. YES and the level push act only on a list with rows.
    pub const CHORDS: &'static [Chord] = checked_chords(&[
        Chord::new(Control::Up, 0, 0),
        Chord::new(Control::Down, 0, 0),
        Chord::new(Control::Left, 0, 0),
        Chord::new(Control::Right, 0, 0),
        Chord::new(Control::Yes, 0, 0),
        Chord::new(Control::LevelPush, 0, 0),
        Chord::new(Control::No, 0, 0),
        Chord::group(Control::EncoderClick(0), 0, 0),
        Chord::new(Control::Level, 0, 0),
    ]);

    /// The stock list's item sensitivity (finding 202): FUNC + LEFT/RIGHT adjusts by half of it.
    pub const STOCK_SENSITIVITY: i32 = 16;

    /// The rows the stock browser list holds until a draw reports the real number ([`set_visible`](Self::set_visible)).
    pub const STOCK_VISIBLE: usize = 5;

    /// An empty list with the stock feel (the stock list encoder, [`TurnCurve::stock_list`]) and the stock window: what a list component starts as. The owner gives it its rows
    /// through `Rows` on each event and the draw gives it the rows its box holds. Until the first draw the window is the stock one ([`STOCK_VISIBLE`](Self::STOCK_VISIBLE) rows): the first draw sets the real
    /// number, so a screen draws before it takes input, or a key before the first frame pages by the stock rows.
    pub fn stock() -> ListCursor {
        ListCursor::new(
            0,
            Self::STOCK_VISIBLE,
            Self::STOCK_SENSITIVITY,
            TurnCurve::stock_list(),
        )
    }

    /// A cursor on row 0 of `count` rows with `visible` rows on screen. `sens` is the item sensitivity (16 in stock): FUNC + LEFT/RIGHT adjusts by half of it.
    pub fn new(count: usize, visible: usize, sens: i32, curve: TurnCurve) -> ListCursor {
        ListCursor {
            count,
            visible: visible.max(1),
            sens,
            selected: 0,
            top: 0,
            curve,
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

    /// The rows the box holds now (at least one): the page a FUNC move steps by and the window the selection must stay in. The draw reports it on every frame.
    pub fn set_visible(&mut self, rows: usize) {
        self.visible = rows.max(1);
        self.top = self.top.min(self.count.saturating_sub(self.visible));
        self.scroll();
    }

    /// The rows the box holds.
    pub const fn visible(&self) -> usize {
        self.visible
    }

    /// The row count changed: keep the selection in range.
    pub fn set_count(&mut self, count: usize) {
        self.count = count;
        self.select(self.selected);
        // a shrunk list must not leave the window past its end
        self.top = self.top.min(self.count.saturating_sub(self.visible));
        self.scroll();
    }

    /// Select `row` (clamped) and bring it into the window.
    pub fn select(&mut self, row: usize) {
        self.select_over(row, |_| true);
    }

    /// Select `row` (clamped) in a list where `selectable` says which rows can be selected (a header cannot): when `row` cannot be, the nearest row after it that can, else the nearest
    /// before it, else (no row can be) `row` itself. Brings it into the window. `handle_over` does the same for the current selection on every call, so the rows may change without it.
    pub fn select_over(&mut self, row: usize, selectable: impl Fn(usize) -> bool) {
        let row = row.min(self.count.saturating_sub(1));
        self.selected = skip::nearest(row, self.count, &selectable);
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

    /// Re-resolve the selection against the rows as they are now: a selection past the end (the rows shrank) goes to the last row, one on a row that cannot be selected to the nearest
    /// that can (an all-header or empty list leaves it where it is), and the window never rests past the end. The cursor never stays on a header whatever the caller did to the rows.
    fn settle(&mut self, selectable: &impl Fn(usize) -> bool) {
        self.top = self.top.min(self.count.saturating_sub(self.visible));
        self.selected = skip::nearest(
            self.selected.min(self.count.saturating_sub(1)),
            self.count,
            selectable,
        );
        self.scroll();
    }

    fn step(&mut self, down: bool, rows: usize, selectable: &impl Fn(usize) -> bool) -> ListAction {
        let last = self.count.saturating_sub(1);
        let target = if down {
            self.selected.saturating_add(rows).min(last)
        } else {
            self.selected.saturating_sub(rows)
        };
        self.finish(target, down, selectable)
    }

    /// Move to `target`, or when it cannot be selected to the nearest row that can, looking on in the direction of the move first and then back towards the row it came from (never past
    /// it, so a move never goes the other way); no such row leaves the selection where it was.
    fn finish(
        &mut self,
        target: usize,
        down: bool,
        selectable: &impl Fn(usize) -> bool,
    ) -> ListAction {
        let next = skip::landing(self.selected, target, down, self.count, selectable);
        if next == self.selected {
            return ListAction::Consumed;
        }
        self.selected = next;
        self.scroll();
        ListAction::Moved
    }

    /// The level encoder: `counts` through the knob motion, which turns the selected row within `0 ..= count - 1`.
    fn turn(
        &mut self,
        now: u32,
        counts: i32,
        coarse: bool,
        selectable: &impl Fn(usize) -> bool,
    ) -> ListAction {
        if self.count == 0 {
            return ListAction::Consumed;
        }
        // the knob's value is an `i32`: a row index past it (a list of billions) saturates, and never wraps into a wrong row
        let at = i32::try_from(self.selected).unwrap_or(i32::MAX);
        let max = i32::try_from(self.count - 1).unwrap_or(i32::MAX);
        let row = self
            .motion
            .turn(now, &self.curve, counts, coarse, at, 0..=max);
        self.finish(row as usize, row > at, selectable)
    }

    /// Apply one event at the block clock reading `now` (`dk_time_blocks`): the level encoder's motion settles itself from it, so nothing ticks the cursor.
    pub fn handle(&mut self, now: u32, event: &ControlEvent) -> ListAction {
        self.handle_over(now, event, |_| true)
    }

    /// The same in a list where `selectable` says which rows can be selected (a header cannot): the arrows, the page move and the level encoder go to the nearest row that can be, in the
    /// direction of the move; at an end with none beyond, the selection stays. Every call first re-resolves the selection against the rows as they are (one past the end, or on a row that cannot be selected, moves to the nearest that can), so no caller has to call `select_over` after the rows change; a pick never fires on a row that cannot be selected.
    pub fn handle_over(
        &mut self,
        now: u32,
        event: &ControlEvent,
        selectable: impl Fn(usize) -> bool,
    ) -> ListAction {
        // Compares, not a `match` over the keys: a dense match compiles to a jump table in the code section, which the ColdFire image check refuses (the system package links this).
        let control = event.control();
        let is = |keys: &[Control]| keys.contains(&control);
        self.settle(&selectable);
        if is(&[Control::Up, Control::Down]) && event.down() {
            let rows = if event.func() { self.visible } else { 1 };
            self.step(control == Control::Down, rows, &selectable)
        } else if is(&[Control::Left, Control::Right]) && event.down() {
            let amount = if event.func() { self.sens / 2 } else { 1 };
            ListAction::Adjusted(if control == Control::Left {
                -amount
            } else {
                amount
            })
        } else if is(&[Control::Yes, Control::LevelPush]) && event.down() && self.count > 0 {
            // the press of a key that acts on its release is taken too (the contract of `Chord`)
            ListAction::Consumed
        } else if is(&[Control::Yes, Control::LevelPush]) && event.tap() && self.count > 0 {
            if !selectable(self.selected) {
                return ListAction::Consumed;
            }
            ListAction::Picked(self.selected)
        } else if control == Control::No && event.tap() {
            ListAction::Back
        } else if is(&[
            Control::Up,
            Control::Down,
            Control::Left,
            Control::Right,
            Control::No,
        ]) {
            // the repeats and the release of a key taken on its press are consumed with it
            ListAction::Consumed
        } else if (is(&[Control::Yes, Control::LevelPush]) && self.count > 0)
            || matches!(control, Control::EncoderClick(_))
        {
            ListAction::Consumed
        } else if control == Control::Level {
            // one state: a pushed event is the coarse event of the filter (the coarse step, the coarse multiplier and the velocity reset of finding 201 section 1)
            self.turn(now, event.delta(), event.pushed(), &selectable)
        } else {
            ListAction::Unhandled
        }
    }
}

mod skip;
#[cfg(test)]
mod tests;
