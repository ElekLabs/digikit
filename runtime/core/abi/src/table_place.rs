//! Where the columns of a platform table lie in firmware memory and what a vacated row holds there: the descriptor of an image, as a host fake takes it (`FakeCore::place_tables`).
//! A service crate that owns the layout of its table (the rows of `core/rows` say where their arrays are) gives it as a [`TablePlace`]; the fake writer lands every fill and vacate at these
//! addresses, so a test reads a row back by address the way a firmware reader would.

/// The most columns of one table (`dkrt_tables::COLUMNS_MAX`).
pub const COLUMNS: usize = 8;

/// The words of a vacant value that is not a row of the array (`Vacant::Words`).
pub const VACANT_WORDS: usize = 8;

/// What a vacated row holds in one column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vacant {
    /// A row of the same array: its place relative to the table's first row (-1 is the row before the table).
    Row(i16),
    /// These words (`count` of them, big endian), repeated to fill the column's row.
    Words([u32; VACANT_WORDS], u8),
}

/// One column: the address of its first row (the table's `first`), the bytes of a row and the vacant value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnPlace {
    pub base: u32,
    pub stride: u16,
    pub vacant: Vacant,
}

impl ColumnPlace {
    /// A column whose vacant value is row `vacant_row` of its own array.
    pub const fn with_vacant_row(base: u32, stride: u16, vacant_row: i16) -> ColumnPlace {
        ColumnPlace {
            base,
            stride,
            vacant: Vacant::Row(vacant_row),
        }
    }

    /// A column whose vacant value is `words`, one after the other and again.
    pub fn with_vacant_words(base: u32, stride: u16, words: &[u32]) -> ColumnPlace {
        let mut w = [0; VACANT_WORDS];
        let n = words.len().min(VACANT_WORDS);
        w[..n].copy_from_slice(&words[..n]);
        ColumnPlace {
            base,
            stride,
            vacant: Vacant::Words(w, n as u8),
        }
    }
}

/// One table of an image: its name, the firmware number of its first row, its rows and its columns in descriptor order (the first is the one the firmware reads to find the row). A table
/// of no rows is not in the image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TablePlace {
    pub name: &'static str,
    pub first: u32,
    pub rows: u32,
    columns: [Option<ColumnPlace>; COLUMNS],
}

impl TablePlace {
    /// The table `name` with no rows.
    pub const fn none(name: &'static str) -> TablePlace {
        TablePlace {
            name,
            first: 0,
            rows: 0,
            columns: [None; COLUMNS],
        }
    }

    /// The table `name` of `rows` rows from number `first`, with no column yet.
    pub const fn new(name: &'static str, first: u32, rows: u32) -> TablePlace {
        TablePlace {
            name,
            first,
            rows,
            columns: [None; COLUMNS],
        }
    }

    /// This table with one more column behind the ones it has (at most [`COLUMNS`]; a column past them is dropped).
    pub fn column(mut self, c: ColumnPlace) -> TablePlace {
        if let Some(slot) = self.columns.iter_mut().find(|s| s.is_none()) {
            *slot = Some(c);
        }
        self
    }

    /// The columns, in descriptor order.
    pub fn columns(&self) -> impl Iterator<Item = &ColumnPlace> {
        self.columns.iter().map_while(Option::as_ref)
    }

    /// Bytes of a whole row: the strides of the columns together.
    pub fn row_bytes(&self) -> usize {
        self.columns().map(|c| c.stride as usize).sum()
    }
}

#[cfg(test)]
mod tests;
