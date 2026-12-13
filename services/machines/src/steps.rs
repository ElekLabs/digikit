//! The turn of a module's parameter row: the service owns it, the stock row keeps only the storage (the value word, the p-lock, the LFO and CC routing, saving).
//!
//! A module's row is a stock row copied for its value class (`devices/*.toml` `[modules.templates]`), so the stock encoder logic would step it by that row's own
//! rules: on a peer-audio device it accumulates four or more counts per step with a lockout, so one detent steps nothing. The service takes the turn instead and steps the value
//! by the range the module declared (`dk_machine_param_set_range`), then stores it through the stock setter (clamped there as well).
//!
//! The rule (the same on every device; the firmware's delta of one turn event counts detents, and a fast turn arrives as a larger delta):
//!
//! - an event of 1 to 4 counts moves the value one unit, and a larger delta (a fast turn) one unit more for each further 4 counts: the stock encoder of the pages that already work
//!   takes 4 counts for a unit, so the feel of an already working device stays, while a single detent still steps;
//! - the word is a signed halfword in units of 1/256, so a range spans at most 255 units: a full sweep is at most 255 detents and no wider-range rule is needed;
//! - the coarse flag is ignored (the stock coarse step rounds a value to whole units, and a module row has whole units);
//! - the result is clamped to the declared range.
//!
//! The values and the declared range are the knob's raw words, unit times 256.
use dkrt_sdk::limits;

/// The units of an event of `counts` signed counts: one for 1 to 4, then one more for each further 4.
fn units(counts: i32) -> i32 {
    let n = counts.unsigned_abs().saturating_add(3) / 4;
    let n = n.min(i32::MAX as u32) as i32;
    if counts < 0 {
        -n
    } else {
        n
    }
}

/// The raw value after `counts` detents (signed) from `raw`, in the range `min ..= max` (raw).
pub fn stepped(raw: i32, counts: i32, min: i32, max: i32) -> i32 {
    let (min, max) = (min >> 8, max >> 8);
    let unit = (raw as i16 as i32) >> 8;
    let next = unit.saturating_add(units(counts));
    // no `clamp`: its assertion on the bounds would put a panic path into the service file
    next.max(min).min(max.max(min)) << 8
}

/// The declared range of each parameter row (raw): set when a module's rows are applied, read by the turn. A row without an owner is never asked (the owner's table says
/// whose it is), so a range of a vacated row is not cleared.
pub struct Steps {
    ranges: [(i32, i32); limits::PARAM_ROWS],
}

impl Steps {
    pub const fn new() -> Steps {
        Steps {
            ranges: [(0, 0); limits::PARAM_ROWS],
        }
    }

    /// The range of parameter row `k` (counted from the first run-time row).
    pub fn set(&mut self, k: usize, min: i32, max: i32) {
        if let Some(r) = self.ranges.get_mut(k) {
            *r = (min, max);
        }
    }

    /// The range of row `k`.
    pub fn range(&self, k: usize) -> Option<(i32, i32)> {
        self.ranges.get(k).copied()
    }
}

impl Default for Steps {
    fn default() -> Steps {
        Steps::new()
    }
}

#[cfg(test)]
mod tests;
