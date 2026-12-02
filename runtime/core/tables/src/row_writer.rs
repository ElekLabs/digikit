use crate::{TableDesc, TableError};

/// How a row's bytes reach the firmware's memory. `row` is the row's place in the table (0 for the first); the writer adds [`TableDesc::first`] where the firmware wants a number.
pub trait RowWriter {
    /// Write `bytes` into one column of the row. The table fills the columns of a row in reverse order, so the first column (the one the firmware reads to find the row) is published last.
    fn fill(&mut self, d: &TableDesc, row: u16, column: u8, bytes: &[u8])
        -> Result<(), TableError>;

    /// Write a whole row from its columns' bytes (one after the other): fill = write the content, then publish last. The default fills the columns in reverse order, so the first
    /// column is written last. A writer whose table has a platform fill function of its own (`TableDesc::custom_fill`) overrides it with one call.
    fn fill_row(&mut self, d: &TableDesc, row: u16, bytes: &[u8]) -> Result<(), TableError> {
        fill_backwards(self, d, row, bytes)
    }

    /// Replace every column of the row with its vacant value, the first column first (hide the row before its bytes change).
    fn vacate(&mut self, d: &TableDesc, row: u16);

    /// Read the first `out.len()` bytes of one column of the row into `out`: the bytes the firmware reads there now, a vacant row's too. `Size` when `out` is longer than the column's
    /// stride, `Column` for a column the table has not.
    fn read(&self, d: &TableDesc, row: u16, column: u8, out: &mut [u8]) -> Result<(), TableError>;

    /// Whether a vacate of the row has taken effect (a deferred write is not yet settled). The grace is counted on the [`ReaderClock`] after that.
    fn settled(&mut self, d: &TableDesc, row: u16) -> bool;
}

/// Fills the columns of `bytes` (a whole row) one at a time, the last column first, so the first column publishes the row. `Size` for bytes that are not a row.
pub fn fill_backwards<W: RowWriter + ?Sized>(
    w: &mut W,
    d: &TableDesc,
    row: u16,
    bytes: &[u8],
) -> Result<(), TableError> {
    if bytes.len() != d.row_bytes() {
        return Err(TableError::Size);
    }
    let mut end = bytes.len();
    for c in (0..d.columns()).rev() {
        let start = end - d.stride(c) as usize;
        w.fill(d, row, c, &bytes[start..end])?;
        end = start;
    }
    Ok(())
}
