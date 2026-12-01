/// Why a table refused a call. Nothing was written when a verb answers an error, except that a [`RowWriter`](crate::RowWriter) error may follow part of a fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TableError {
    /// The descriptor is not valid (magic, rows, columns, readers, flags or strides); the table is not bound.
    BadDesc,
    /// Two tables of the image have the same name.
    DuplicateName,
    /// The image has no table of that name.
    Missing,
    /// Every row is leased, held, retiring or stuck.
    Full,
    /// The key has a row already.
    Exists,
    /// The row is not free, or for `add_at` held by another service (for `add_at` and `hold`).
    Busy,
    /// The row number is not in the table.
    Range,
    /// The row is not leased (for `park`) or not leased or held (for `put`, `release`).
    NotLive,
    /// The bytes are not the size of the row or of the column, or the state block has fewer rows than the descriptor.
    Size,
    /// The column is not in the table.
    Column,
    /// The writer refused.
    Write,
    /// A word of the row points into a module's memory (a service copies what the firmware reads into its own or platform memory); the writer refused in a host or debug build.
    PtrRange,
    /// The call is outside `start_in` for `open`, or the handle is not one the core handed out.
    Context,
}

/// The load status of each error, by discriminant. A table, not a `match`: the compiler turns a match of constants into a lookup table in the code section, which the ColdFire
/// objects' instruction check (`patchkit dko isa-check`) reads as illegal instructions.
static STATUS: [i32; 13] = {
    use dkrt_sdk::{
        E_BUSY, E_CONTEXT, E_EXISTS, E_MISSING, E_NOT_FOUND, E_PTR_RANGE, E_RANGE, E_TABLE,
        E_TABLE_FULL,
    };
    [
        E_TABLE,      // BadDesc
        E_TABLE,      // DuplicateName
        E_MISSING,    // Missing
        E_TABLE_FULL, // Full
        E_EXISTS,     // Exists
        E_BUSY,       // Busy
        E_RANGE,      // Range
        E_NOT_FOUND,  // NotLive
        E_RANGE,      // Size
        E_RANGE,      // Column
        E_TABLE,      // Write
        E_PTR_RANGE,  // PtrRange
        E_CONTEXT,    // Context
    ]
};

impl TableError {
    /// The load status a service sees (`CoreApi` table verbs answer it as a negative number).
    pub fn status(self) -> i32 {
        STATUS[self as usize]
    }
}

#[cfg(test)]
mod tests;
