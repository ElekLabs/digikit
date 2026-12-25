//! [`StockCombo`]: a key combination that acts everywhere on stock, and [`stock_action`], what the device's firmware does on the keys of a binding. The tables are generated from
//! `devices/<device>-keys.toml` (`stock_tables.rs`); what a combination takes is the rule of the pack-time check (`StockKeys::clashes`) in the terms of the shortcuts service's chords
//! (`KeyPair`): the binding's hold key is a hold key of the combination and its press keys share one with it.

use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;

/// Hold a key of `hold`, press a key of `press`.
pub struct StockCombo {
    hold: KeyRange,
    press: KeyRange,
    /// What the user reads.
    name: &'static str,
}

impl StockCombo {
    pub(crate) const fn new(hold: KeyRange, press: KeyRange, name: &'static str) -> StockCombo {
        StockCombo { hold, press, name }
    }

    fn taken_by(&self, keys: &KeyPair) -> bool {
        self.hold.contains(u32::from(keys.hold())).is_some() && self.press.overlaps(&keys.press())
    }
}

/// The name of what the device with runtime id `device` does on `keys` (the first combination of its keys file that they take); `None` when they are free, or for a device with no table.
pub fn stock_action(device: u32, keys: &KeyPair) -> Option<&'static str> {
    crate::stock_tables::stock_combos(device)
        .iter()
        .find(|combo| combo.taken_by(keys))
        .map(|combo| combo.name)
}

#[cfg(test)]
mod tests;
