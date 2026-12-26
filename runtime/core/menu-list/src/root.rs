//! [`RootList`]: the one owner of the rows of the DIGIKIT root. The fixed rows come first (with `SAFE: <reason>` on top in safe mode), then one row for each row of the module registry
//! ([`MenuRows`]), by name. It holds the module rows' keys and their order, not their texts, and reads the registry again only when its revision moved. The cursor is the page's: `sync`
//! takes its row and returns the row of the same thing.

use crate::sort::by_name_text;
use crate::{MenuRowKey, MenuRows, RowText};
use dkrt_sdk::{E_NOT_FOUND, OK};

#[cfg(test)]
mod tests;

/// The bytes of a row's text.
pub const TEXT_BYTES: usize = 24;
/// The most module rows: one for each module record.
pub const MODULE_ROWS: usize = dkrt_sdk::REC_CEIL;

/// What YES on a row asks for; the numbers are `DKM_ROOT_*` of `dkm_pages.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum RootAction {
    Safe = 0,
    About = 1,
    Health = 2,
    Memory = 3,
    Modules = 4,
    Shortcuts = 5,
    Module = 6,
}

type FixedRow = (RootAction, &'static str);

/// The rows that are always there.
const ALWAYS: [FixedRow; 4] = [
    (RootAction::About, "ABOUT"),
    (RootAction::Health, "HEALTH"),
    (RootAction::Memory, "MEMORY"),
    (RootAction::Modules, "MODULES"),
];
/// SHORTCUTS is a fixed row until the shortcuts module publishes its own: the change that brings the module empties this.
const UNTIL_SHORTCUTS_IS_A_MODULE: [FixedRow; 1] = [(RootAction::Shortcuts, "SHORTCUTS")];
const FIXED: usize = ALWAYS.len() + UNTIL_SHORTCUTS_IS_A_MODULE.len();

/// One module row: its key and where the registry has it.
#[derive(Clone, Copy)]
struct Slot {
    key: MenuRowKey,
    at: u8,
}

pub struct RootList {
    /// The text of the SAFE row, empty when safe mode is off.
    safe: RowText<TEXT_BYTES>,
    modules: [Slot; MODULE_ROWS],
    count: usize,
    revision: u32,
    /// A key did not open: read the rows again, whatever the revision says.
    stale: bool,
}

impl RootList {
    /// `safe` is why safe mode is on (empty: it is not).
    pub fn new(safe: &str, rows: &impl MenuRows) -> RootList {
        let mut root = RootList {
            safe: RowText::EMPTY,
            modules: [Slot {
                key: MenuRowKey::new(0, 0),
                at: 0,
            }; MODULE_ROWS],
            count: 0,
            revision: 0,
            stale: false,
        };
        if !safe.is_empty() {
            root.safe.out().put("SAFE: ").put(safe);
        }
        root.read(rows);
        root
    }

    fn safe_rows(&self) -> usize {
        usize::from(!self.safe.is_empty())
    }

    /// The row of the first module row's place.
    fn fixed_rows(&self) -> usize {
        self.safe_rows() + FIXED
    }

    /// The rows of the root.
    pub fn count(&self) -> usize {
        self.fixed_rows() + self.count
    }

    /// The first module row, when there is one: the dotted line stands above it.
    pub fn first_module(&self) -> Option<usize> {
        (self.count != 0).then(|| self.fixed_rows())
    }

    fn fixed(&self, row: usize) -> Option<FixedRow> {
        let row = row.checked_sub(self.safe_rows())?;
        if row < ALWAYS.len() {
            Some(ALWAYS[row])
        } else {
            UNTIL_SHORTCUTS_IS_A_MODULE.get(row - ALWAYS.len()).copied()
        }
    }

    fn slot(&self, row: usize) -> Option<Slot> {
        let i = row.checked_sub(self.fixed_rows())?;
        self.modules[..self.count].get(i).copied()
    }

    /// What row `row` asks for.
    pub fn action(&self, row: usize) -> RootAction {
        if row < self.safe_rows() {
            RootAction::Safe
        } else if let Some((action, _)) = self.fixed(row) {
            action
        } else {
            RootAction::Module
        }
    }

    /// The text of row `row` into `out`; empty past the last row.
    pub fn text(&self, rows: &impl MenuRows, row: usize, out: &mut RowText<TEXT_BYTES>) {
        *out = RowText::EMPTY;
        if row < self.safe_rows() {
            *out = self.safe;
        } else if let Some((_, word)) = self.fixed(row) {
            out.out().put(word);
        } else if let Some(slot) = self.slot(row) {
            if rows.row(usize::from(slot.at), out) != Some(slot.key) {
                *out = RowText::EMPTY;
            }
        }
    }

    /// The keys and their order as the registry has them now: an insertion by name, equal names in load order.
    fn read(&mut self, rows: &impl MenuRows) {
        self.revision = rows.revision();
        self.stale = false;
        self.count = 0;
        let mut name = RowText::<TEXT_BYTES>::EMPTY;
        let mut other = RowText::<TEXT_BYTES>::EMPTY;
        for at in 0..rows.count().min(MODULE_ROWS) {
            let Some(key) = rows.row(at, &mut name) else {
                continue;
            };
            let mut to = 0;
            while to < self.count {
                rows.row(usize::from(self.modules[to].at), &mut other);
                if by_name_text(name.as_str(), other.as_str()).is_lt() {
                    break;
                }
                to += 1;
            }
            let mut i = self.count;
            while i > to {
                self.modules[i] = self.modules[i - 1];
                i -= 1;
            }
            self.modules[to] = Slot { key, at: at as u8 };
            self.count += 1;
        }
    }

    /// Reads the rows again when they changed, else does nothing. `cursor` is the row the cursor is on; returns where it goes then: the row of the same key, else of the same module
    /// loaded again, else the nearest.
    pub fn sync(&mut self, rows: &impl MenuRows, cursor: usize) -> Option<usize> {
        if !self.stale && rows.revision() == self.revision {
            return None;
        }
        let was = self.slot(cursor);
        self.read(rows);
        let Some(was) = was else {
            // a fixed row keeps its place
            return Some(cursor.min(self.count() - 1));
        };
        let slots = &self.modules[..self.count];
        let found = slots
            .iter()
            .position(|s| s.key == was.key)
            .or_else(|| slots.iter().position(|s| s.key.path() == was.key.path()));
        Some(match found {
            Some(i) => self.fixed_rows() + i,
            None => cursor.min(self.count() - 1),
        })
    }

    /// YES on a module row: opens its page. Returns the code of a refusal to tell the user; a row that is gone says nothing, and the next `sync` reads the rows again.
    pub fn open(&mut self, rows: &impl MenuRows, row: usize) -> Option<i32> {
        let slot = self.slot(row)?;
        let status = rows.open(slot.key);
        if status == E_NOT_FOUND {
            self.stale = true;
            return None;
        }
        (status != OK).then_some(status)
    }
}
