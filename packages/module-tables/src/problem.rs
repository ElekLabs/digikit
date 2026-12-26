//! [`Problem`]: what [`crate::check`] refuses, and where.

use crate::Fault;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableKind {
    Machines,
    Effects,
    Parameters,
    Pages,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    /// The field at this byte offset does not read.
    Unreadable(u32, Fault),
    /// An id that is not 1 to 31 characters of `a-z`, `0-9`, `-` and `_`.
    BadId,
    /// An id, or its hash, given twice: a machine or an effect in the module, a parameter in its unit.
    DuplicateId,
    /// A label or a short label that is empty, too long or not printable ASCII.
    BadText,
    /// A `unit` that is no machine or effect of the module (a page: no machine).
    UnknownUnit,
    /// A field that means nothing for this kind of entry, by its name.
    FieldOfNoKind(&'static str),
    /// A value that the field cannot hold, by its name.
    BadValue(&'static str),
    /// A range without `min` below `max`, a default outside it, or one a knob word cannot hold.
    BadRange,
    /// `above` that names no earlier knob of the same machine, or one that already has a pair.
    BadPair,
    /// A bind of a page to no parameter of its machine, or of an unknown kind.
    BadBind,
    /// A pointer to a function or a glyph that is odd or outside the image, by the field's name.
    BadPointer(&'static str),
    /// More parameters than the knobs of an effect page.
    TooManyKnobs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Problem {
    pub table: TableKind,
    pub entry: u32,
    pub rule: Rule,
}
