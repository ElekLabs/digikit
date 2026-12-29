//! The stock parameter row behind a code: whether it is a knob, whether it is still the knob that was saved, and which machine has it. A row is read where it lies.
use crate::mappings::ANY_MACHINE;

/// The first words of a parameter row. Those read here name the knob: owner (0), place in the value array (1), CC (6) and NRPN number (7). They are the same over
/// the OS versions of a device (finding 249); the range is not read, a service may move it. Words 10 to 12 are the addresses of the long name, the owner's name and
/// the short name (finding 250); the shortest row of a device has 13 words.
pub type StockRow = [u32; 13];
/// The words of a row that are the addresses of its texts.
pub const NAME_WORD: usize = 10;
pub const OWNER_NAME_WORD: usize = 11;
pub const SHORT_NAME_WORD: usize = 12;

/// The names of a knob, as the addresses of the firmware's own texts, which lie in memory for good: nothing is copied (`dk_midi_names`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct StockNames {
    pub name: u32,
    pub owner: u32,
    pub short_name: u32,
}

/// The names of the knob of `row`.
pub fn names(row: &StockRow) -> StockNames {
    StockNames {
        name: row[NAME_WORD],
        owner: row[OWNER_NAME_WORD],
        short_name: row[SHORT_NAME_WORD],
    }
}

/// The owner word of a row that is no knob.
const NO_OWNER: u32 = u32::MAX;

pub fn is_knob(row: &StockRow) -> bool {
    row[0] != NO_OWNER
}

/// The check that a saved mapping holds: another OS with another row at the code is noticed.
pub fn check(row: &StockRow) -> u32 {
    row[0].rotate_left(24) ^ row[1].rotate_left(16) ^ row[6].rotate_left(8) ^ row[7]
}

/// The machine type a track must have for the knob of `row`. The owners below the device's count of stock machine types (`TrackLimits`) are those types (finding 249); every other
/// knob is on a track whatever its machine.
pub fn machine(row: &StockRow, stock_types: u32) -> u8 {
    if row[0] < stock_types && row[0] < u32::from(ANY_MACHINE) {
        row[0] as u8
    } else {
        ANY_MACHINE
    }
}

#[cfg(test)]
mod tests;
