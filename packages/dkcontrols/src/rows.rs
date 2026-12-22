/// The rows of a list, read on every event: the behaviour keeps no copy, so the count and the rows may change while the list is open.
pub trait Rows {
    /// How many rows there are now.
    fn count(&self) -> usize;
    /// Whether the cursor may rest on `row` (below `count`): a group header may not. This is the one definition of "not selectable"; a drawing of the same rows reads the same fact.
    fn selectable(&self, row: usize) -> bool;
}

/// No rows: for a focus whose components need none.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRows;

impl Rows for NoRows {
    fn count(&self) -> usize {
        0
    }

    fn selectable(&self, _row: usize) -> bool {
        false
    }
}
