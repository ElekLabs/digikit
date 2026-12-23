//! `Reason`: why a module's tables are refused. The number is what the `BINDINGS_REFUSED` log event carries (`sdk/proto/dk/log/module.proto`).

/// Which table a refusal is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Table {
    /// Neither: the module as a whole (its id clashes, or the directory has no room).
    Module = 0,
    /// `dk_module_actions`.
    Actions = 1,
    /// `dk_module_bindings`.
    Bindings = 2,
}

/// Why the tables were refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reason {
    /// A table without its count, a count or a first entry that cannot be read, or entries that do not lie whole inside the image.
    NotWhole = 1,
    /// A count over the module limit.
    OverLimit = 2,
    /// A stride (the `size` of the first entry) under the least an entry has.
    BadStride = 3,
    /// A string, a callback or the argument of an entry outside the image, a string with no end, or an odd callback.
    OutsideImage = 4,
    /// An action whose kind is not a trigger.
    NotTrigger = 5,
    /// A reserved field of an action that is not 0 or NULL.
    ReservedSet = 6,
    /// An action id given twice, a trigger with no `on`, or a binding whose target is no action of the module.
    BadId = 7,
    /// A binding whose source kind this runtime does not know.
    UnknownSource = 8,
    /// Another loaded module has the same module id.
    IdClash = 9,
    /// The directory holds as many modules with tables as it has room for.
    NoRoom = 10,
}

/// A refusal: the table, the entry that is wrong (`None`: the table as a whole) and why.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Refusal {
    pub(crate) table: Table,
    pub(crate) entry: Option<u32>,
    pub(crate) reason: Reason,
}

impl Refusal {
    pub(crate) const fn of(table: Table, entry: Option<u32>, reason: Reason) -> Refusal {
        Refusal {
            table,
            entry,
            reason,
        }
    }

    /// The arguments of the `BINDINGS_REFUSED` log event after the module: the table, the entry (`u32::MAX` for the table as a whole) and the reason.
    pub(crate) fn log_args(&self) -> [u32; 3] {
        [
            self.table as u32,
            self.entry.unwrap_or(u32::MAX),
            self.reason as u32,
        ]
    }
}
