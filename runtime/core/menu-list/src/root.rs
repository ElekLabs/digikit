//! The rows of the DIGIKIT root: ABOUT, HEALTH, MEMORY, MODULES and SHORTCUTS, with `SAFE: <reason>` above them in safe mode.

use crate::RowText;

#[cfg(test)]
mod tests;

/// The bytes of a row's text.
pub const TEXT_BYTES: usize = 24;
/// The most rows.
pub const ROWS: usize = 6;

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
}

const ACTIONS: [(RootAction, &str); ROWS] = [
    (RootAction::Safe, "SAFE: "),
    (RootAction::About, "ABOUT"),
    (RootAction::Health, "HEALTH"),
    (RootAction::Memory, "MEMORY"),
    (RootAction::Modules, "MODULES"),
    (RootAction::Shortcuts, "SHORTCUTS"),
];

fn first(safe: &str) -> usize {
    usize::from(safe.is_empty())
}

/// The rows into `out`, `safe` why safe mode is on (empty: it is not); returns how many.
pub fn rows(safe: &str, out: &mut [RowText<TEXT_BYTES>; ROWS]) -> usize {
    let from = first(safe);
    for (to, &(action, word)) in out.iter_mut().zip(ACTIONS.iter().skip(from)) {
        *to = RowText::EMPTY;
        let mut to = to.out();
        to.put(word);
        if action == RootAction::Safe {
            to.put(safe);
        }
    }
    ROWS - from
}

/// What row `row` asks for.
pub fn action(safe: &str, row: usize) -> RootAction {
    ACTIONS[(first(safe) + row).min(ROWS - 1)].0
}
