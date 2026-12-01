/// One column of a platform table in firmware memory: the flashed `dk_table_column` (`sdk/include/dk/platform/table.h`, 12 bytes, big-endian): the base address of row 0, the bytes
/// a row has in it, and the vacant value. The vacant value is a row of the image (`vacant_row`, the gap, template or fallback row) or, with no such row (`NO_ROW`), one word
/// repeated through the column's bytes (`vacant_word`, a null pointer for instance).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColumnMem {
    base: u32,
    stride: u16,
    vacant_row: u16,
    vacant_word: u32,
}

/// `vacant_row` of a column that has no vacant row: its vacant value is `vacant_word`. (`i16::MIN` as the flashed halfword.)
pub(crate) const NO_ROW: u16 = 0x8000;
/// Bytes of one flashed column entry.
pub(crate) const COLUMN_BYTES: usize = 12;

impl ColumnMem {
    pub(crate) const NONE: ColumnMem = ColumnMem {
        base: 0,
        stride: 0,
        vacant_row: NO_ROW,
        vacant_word: 0,
    };

    /// The column of one flashed entry (12 bytes, big-endian).
    pub(crate) fn parse(b: &[u8]) -> ColumnMem {
        ColumnMem {
            base: u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            stride: u16::from_be_bytes([b[4], b[5]]),
            vacant_row: u16::from_be_bytes([b[6], b[7]]),
            vacant_word: u32::from_be_bytes([b[8], b[9], b[10], b[11]]),
        }
    }

    pub(crate) fn new(base: u32, stride: u16, vacant_row: u16, vacant_word: u32) -> ColumnMem {
        ColumnMem {
            base,
            stride,
            vacant_row,
            vacant_word,
        }
    }

    /// The address of `row` (the place in the table) in this column.
    pub(crate) fn at(&self, row: u16) -> u32 {
        self.base.wrapping_add(row as u32 * self.stride as u32)
    }

    pub(crate) fn stride(&self) -> u16 {
        self.stride
    }

    /// The address of the row whose bytes are the vacant value, or `None` for a repeated word.
    pub(crate) fn vacant_at(&self) -> Option<u32> {
        (self.vacant_row != NO_ROW).then(|| {
            self.base.wrapping_add(
                (self.vacant_row as i16 as i32 as u32).wrapping_mul(self.stride as u32),
            )
        })
    }

    /// Byte `i` of a column whose vacant value is the repeated word.
    pub(crate) fn vacant_byte(&self, i: usize) -> u8 {
        self.vacant_word.to_be_bytes()[i % 4]
    }
}
