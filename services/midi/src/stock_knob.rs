//! The stock parameter row behind a code: whether it is a knob, whether it is still the knob that was saved, and which machine has it. A row is read where it lies.
use crate::mappings::ANY_MACHINE;
use dkrt_abi::profiles;

/// The first words of a parameter row. Those read here name the knob: owner (0), place in the value array (1), CC (6) and NRPN number (7). They are the same over
/// the OS versions of a device (finding 249); the range is not read, a service may move it.
pub type StockRow = [u32; 8];

/// The owner word of a row that is no knob.
const NO_OWNER: u32 = u32::MAX;

pub fn is_knob(row: &StockRow) -> bool {
    row[0] != NO_OWNER
}

/// The check that a saved mapping holds: another OS with another row at the code is noticed.
pub fn check(row: &StockRow) -> u32 {
    row[0].rotate_left(24) ^ row[1].rotate_left(16) ^ row[6].rotate_left(8) ^ row[7]
}

/// The machine type a track must have for the knob of `row`. The owners below the device's count of stock machine types are those types (finding 249); every other
/// knob is on a track whatever its machine.
pub fn machine(row: &StockRow, stock_types: u32) -> u8 {
    if row[0] < stock_types && row[0] < u32::from(ANY_MACHINE) {
        row[0] as u8
    } else {
        ANY_MACHINE
    }
}

/// (device id, its count of stock machine types), taken at compile time so that asking costs no table of whole profiles.
static STOCK_TYPES: [(u32, u32); profiles::ALL.len()] = {
    let mut all = [(0, 0); profiles::ALL.len()];
    let mut i = 0;
    while i < all.len() {
        all[i] = (profiles::ALL[i].id, profiles::ALL[i].stock_machine_types);
        i += 1;
    }
    all
};

/// The count of stock machine types of the device `id`.
pub fn stock_types(id: u32) -> u32 {
    STOCK_TYPES
        .iter()
        .find(|(device, _)| *device == id)
        .map_or(0, |&(_, types)| types)
}

#[cfg(test)]
mod tests;
