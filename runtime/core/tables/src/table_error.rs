/// Why a table refused a call. Nothing was written when a verb answers an error, except that a [`RowWriter`](crate::RowWriter) error may follow part of a fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableError {
    /// The descriptor is not valid (magic, rows, columns, readers or strides); the table is not bound.
    BadDesc,
    /// Two tables of the image have the same name.
    DuplicateName,
    /// The image has no table of that name.
    Missing,
    /// Another package holds the table.
    Held,
    /// The caller did not open the table.
    NotOpen,
    /// Every row is leased, held, retiring or stuck.
    Full,
    /// The key has a row already.
    Exists,
    /// The row is not free or held by the service (for `add_at` and `hold`), or not usable now.
    Busy,
    /// The row is held but a parked consumer has not left it yet (for `add_at`): try again when the row is idle.
    Waiting,
    /// The row number is not in the table.
    Range,
    /// The row is not leased (for `park`) or not leased or held (for `put`, `release`).
    NotLive,
    /// The bytes are not the size of the row or of the column.
    Size,
    /// The column is not in the table.
    Column,
    /// The writer refused.
    Write,
}
