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
    /// The id of a machine or an effect, or its hash, given twice in the module.
    DuplicateId,
    /// The id of a parameter, or its hash, that the earlier parameter at this place has: of the same unit or of another.
    ParameterIdTaken(u32),
    /// A label or a short label that is empty, too long or not printable ASCII.
    BadText,
    /// A `unit` that is no machine or effect of the module (a page: no machine).
    UnknownUnit,
    /// A field that means nothing for this kind of entry, by its name.
    FieldOfNoKind(&'static str),
    /// A value that the field cannot hold, by its name.
    BadValue(&'static str),
    /// A range with `max` below `min`, a default outside it, or one that the knob (`feel`) cannot hold. An effect needs `min` below `max`.
    BadRange,
    /// A reserved byte that is not 0.
    Reserved,
    /// A canvas page with no bind.
    NoBinds,
    /// A canvas page whose place (first or second) another page of the machine has, or a second entry for the knob page of a machine.
    PageTaken,
    /// The texts of a knob page for a machine with no parameter.
    NoKnobPage,
    /// More pages than a module has: the canvas pages and one knob page for each machine with knobs.
    TooManyPages,
    /// `above` that names no earlier knob of the same machine, or one that already has a pair.
    BadPair,
    /// A bind of a page to no parameter of its machine, or of an unknown kind.
    BadBind,
    /// A pointer to a function or a glyph that is odd or outside the image, by the field's name.
    BadPointer(&'static str),
    /// More parameters than the knobs of a machine or an effect.
    TooManyKnobs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Problem {
    pub table: TableKind,
    pub entry: u32,
    pub rule: Rule,
}
