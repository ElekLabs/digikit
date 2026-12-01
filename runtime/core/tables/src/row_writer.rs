use crate::{TableDesc, TableError};

/// How a row's bytes reach the firmware's memory. `row` is the row's place in the table (0 for the first); the writer adds [`TableDesc::first`] where the firmware wants a number.
pub trait RowWriter {
    /// Write `bytes` into one column of the row. The table fills the columns of a row in reverse order, so the first column (the one the firmware reads to find the row) is published last.
    fn fill(&mut self, d: &TableDesc, row: u16, column: u8, bytes: &[u8])
        -> Result<(), TableError>;

    /// Replace every column of the row with its vacant value, the first column first (hide the row before its bytes change).
    fn vacate(&mut self, d: &TableDesc, row: u16);

    /// Whether a vacate of the row has taken effect for every reader that does not need a [`ReaderClock`] (a deferred write is not yet settled).
    fn settled(&mut self, d: &TableDesc, row: u16) -> bool;
}
