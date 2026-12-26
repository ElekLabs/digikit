//! [`Row`]: one row of a page of the menu (`dkm_row` of `dkm_row.h`): a label, a value, and a bar when the figure is a share of a limit. A row with no value is a note. A page is asked for one row at
//! a time ([`Picker`]), so no table of rows is kept.

use crate::RowText;

/// The bytes of a label and of a value, their NUL included.
pub const LABEL_BYTES: usize = 48;
pub const VALUE_BYTES: usize = 52;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub(crate) label: RowText<LABEL_BYTES>,
    pub(crate) value: RowText<VALUE_BYTES>,
    /// The bar is `level` of `max`; no bar when `max` is 0.
    pub(crate) level: u32,
    pub(crate) max: u32,
}

impl Row {
    pub const BLANK: Row = Row {
        label: RowText::EMPTY,
        value: RowText::EMPTY,
        level: 0,
        max: 0,
    };

    pub fn label(&self) -> &str {
        self.label.as_str()
    }

    pub fn value(&self) -> &str {
        self.value.as_str()
    }

    /// The bar's level and maximum, none for a figure that is no share of a limit.
    pub fn bar(&self) -> Option<(u32, u32)> {
        (self.max != 0).then_some((self.level, self.max))
    }
}

/// Walks the rows of a page and fills the one wanted: the page's code names every row in order, and only row `want` is written.
pub(crate) struct Picker<'r> {
    want: usize,
    count: usize,
    out: &'r mut Row,
}

impl<'r> Picker<'r> {
    pub(crate) fn new(want: usize, out: &'r mut Row) -> Picker<'r> {
        Picker {
            want,
            count: 0,
            out,
        }
    }

    /// The rows named so far.
    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// The next row, labelled `label`: the row to fill when it is the wanted one.
    pub(crate) fn row(&mut self, label: &[u8]) -> Option<&mut Row> {
        let wanted = self.count == self.want;
        self.count += 1;
        if !wanted {
            return None;
        }
        *self.out = Row::BLANK;
        self.out.label.out().push(label);
        Some(self.out)
    }
}
