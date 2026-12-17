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
