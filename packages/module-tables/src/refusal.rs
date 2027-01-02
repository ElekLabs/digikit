//! [`Refusal`]: why [`crate::ModuleDeclaration`] refuses a module's declaration tables, as the device's `DECLARATION_REFUSED` log event carries it
//! (`sdk/proto/dk/log/module.proto`).

use crate::TableKind;

/// Why the tables were refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    /// A table without its count, a count or a first entry that cannot be read, or entries that do not lie whole inside the image.
    NotWhole = 1,
    /// More entries than a module may have.
    OverLimit = 2,
    /// A stride (the `size` of the first entry) that no SDK gave out ([`crate::RecordSizes`]).
    BadStride = 3,
    /// A field that does not read: a string or a function outside the image, a string with no end, an odd address, a pointer where a number is expected.
    Unreadable = 4,
    /// A text longer than its field.
    TextTooLong = 5,
    /// A glyph that is odd or outside the image, or a page with only one of `draw` and `input`.
    BadPointer = 6,
    /// A `unit`, an `above` or a bind that names no entry of the module; the texts of a knob page that the machine does not have, has twice, or with a field of a canvas page.
    BadReference = 7,
}

/// A refusal: the table, the entry that is wrong (`None`: the table as a whole) and why.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Refusal {
    pub(crate) table: TableKind,
    pub(crate) entry: Option<u32>,
    pub(crate) reason: Reason,
}

impl Refusal {
    pub(crate) const fn of(table: TableKind, entry: Option<u32>, reason: Reason) -> Refusal {
        Refusal {
            table,
            entry,
            reason,
        }
    }

    /// The table (1 machines, 2 effects, 3 parameters, 4 pages), the entry (`u32::MAX` for the table as a whole) and the reason.
    pub fn log_args(&self) -> [u32; 3] {
        [
            self.table as u32 + 1,
            self.entry.unwrap_or(u32::MAX),
            self.reason as u32,
        ]
    }
}
