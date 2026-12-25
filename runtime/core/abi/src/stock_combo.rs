//! [`StockCombo`]: a key combination that acts everywhere on stock, and [`stock_action`], what the device's firmware does on the keys of a binding. The tables are generated from
//! `devices/<device>-keys.toml` (`stock_tables.rs`); what a combination takes is the rule of the pack-time check (`StockKeys::clashes`) in the terms of the shortcuts service's chords
//! (`KeyPair`): the binding's hold key is a hold key of the combination and its press keys share one with it.

use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;

/// Hold a key of `hold`, press a key of `press`. One row serves every device that has the same combination by the same name, and no row holds a pointer.
pub struct StockCombo {
    hold: KeyRange,
    press: KeyRange,
    /// Where the name lies in the names of the tables.
    at: u16,
    len: u8,
    /// The devices that have the row, a bit each (`stock_tables::device_bit`).
    devices: u8,
}

impl StockCombo {
    pub(crate) const fn new(
        hold: KeyRange,
        press: KeyRange,
        at: u16,
        len: u8,
        devices: u8,
    ) -> StockCombo {
        StockCombo {
            hold,
            press,
            at,
            len,
            devices,
        }
    }

    fn taken_by(&self, keys: &KeyPair) -> bool {
        self.hold.contains(u32::from(keys.hold())).is_some() && self.press.overlaps(&keys.press())
    }

    /// What the user reads.
    fn name(&self) -> &'static str {
        let at = usize::from(self.at);
        crate::stock_tables::NAMES
            .get(at..at + usize::from(self.len))
            .unwrap_or(UNKNOWN)
    }
}

/// What a binding is said to take on a device the tables do not know: its keys are not known to be free.
const UNKNOWN: &str = "UNKNOWN KEYS";

/// The name of what the device with runtime id `device` does on `keys` (the combination of its keys file that they take); `None` when they are free. For a device with no table
/// every binding takes [`UNKNOWN`]: the page asks, and never takes a key for free unasked.
pub fn stock_action(device: u32, keys: &KeyPair) -> Option<&'static str> {
    let Some(bit) = crate::stock_tables::device_bit(device) else {
        return Some(UNKNOWN);
    };
    crate::stock_tables::COMBOS
        .iter()
        .find(|combo| combo.devices & bit != 0 && combo.taken_by(keys))
        .map(StockCombo::name)
}

#[cfg(test)]
mod tests;
