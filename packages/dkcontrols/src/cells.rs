use crate::TurnCurve;

/// What one cell holds, read from the caller on every event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    /// A number from `min` to `max` (both may change from frame to frame).
    Number { min: i32, max: i32 },
    /// One of `labels` choices (2 to 16), the value `0 ..= labels - 1`.
    Choice { labels: u8 },
}

/// One cell as the caller shows it now: its kind, its value (the caller owns it) and the feel of its encoder (resolved by the caller from the cell's role).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub kind: CellKind,
    pub value: i32,
    pub curve: TurnCurve,
}

impl Cell {
    /// The lowest and highest value of the cell (a choice is `0 ..= labels - 1`; a `max` below `min` is `min`).
    pub fn span(&self) -> (i32, i32) {
        match self.kind {
            CellKind::Number { min, max } => (min, max.max(min)),
            CellKind::Choice { labels } => (0, i32::from(labels.max(1)) - 1),
        }
    }

    /// Whether the range fits the feel: a range above 0 smaller than one step of its [unit](crate::ValueUnit::step) (a stock role steps 256 words, so 0 to 15 would jump to the end
    /// on the first detent) does not. A single value always fits.
    pub fn fits(&self) -> bool {
        let (min, max) = self.span();
        let range = max.saturating_sub(min);
        range == 0 || range >= self.curve.unit().step()
    }
}

/// The cells of a parameter page, read per event: the behaviour keeps no copy, so the count and the kinds may change while the page is open.
pub trait Cells {
    /// How many cells there are now.
    fn count(&self) -> usize;
    /// Cell `index` (below `count`).
    fn cell(&self, index: usize) -> Cell;
}

/// No cells: for a focus whose components need none.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoCells;

impl Cells for NoCells {
    fn count(&self) -> usize {
        0
    }

    fn cell(&self, _index: usize) -> Cell {
        unreachable!("NoCells has no cell")
    }
}

#[cfg(test)]
mod tests;
