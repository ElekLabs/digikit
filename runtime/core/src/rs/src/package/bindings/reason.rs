//! `Reason`: why a module's tables, or its menu row, are refused. The number is what the `BINDINGS_REFUSED` log event carries (`sdk/proto/dk/log/module.proto`).
use dkrt_sdk::{limits, E_FORMAT, E_TABLE_FULL};

/// Which table a refusal is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Table {
    /// Neither: the module as a whole (its id clashes).
    Module = 0,
    /// `dk_module_actions`.
    Actions = 1,
    /// `dk_module_bindings`.
    Bindings = 2,
    /// `dk_module_menu_row`.
    MenuRow = 3,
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
    /// The module still exports the table `dk_module_bindings` replaced: it has to be rebuilt.
    Replaced = 10,
    /// The loaded modules and this one declare more actions, or more default key bindings, than the shortcuts hold (`Refusal::limit`).
    Full = 11,
    /// An action is for a page whose id is the empty string, which names no page.
    EmptyPage = 12,
    /// A menu row with no `open`.
    NoOpen = 13,
    /// A module's menu row with a text or of a module with no name, or a service's without a text the menu can show.
    BadText = 14,
    /// A key binding whose hold or press is no key of the SDK (`dkrt_sdk::binding_keys`).
    BadKeys = 15,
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

    /// The most entries of the table that all loaded modules may declare together, for a refusal because the shortcuts are full; 0 for any other.
    fn limit(&self) -> u32 {
        match (self.reason, self.table) {
            (Reason::Full, Table::Actions) => limits::SHORTCUT_ACTIONS as u32,
            (Reason::Full, Table::Bindings) => limits::SHORTCUT_BINDINGS as u32,
            (Reason::Full, Table::MenuRow) => dkrt_sdk::REC_CEIL as u32,
            _ => 0,
        }
    }

    /// The status the load is refused with.
    pub(crate) fn status(&self) -> i32 {
        match self.reason {
            Reason::Full => E_TABLE_FULL,
            _ => E_FORMAT,
        }
    }

    /// The arguments of the `BINDINGS_REFUSED` log event after the module: the table, the entry (`u32::MAX` for the table as a whole), the reason and the limit (`limit`).
    pub(crate) fn log_args(&self) -> [u32; 4] {
        [
            self.table as u32,
            self.entry.unwrap_or(u32::MAX),
            self.reason as u32,
            self.limit(),
        ]
    }
}
