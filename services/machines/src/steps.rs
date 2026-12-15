//! The turn of a module's parameter row: the service owns it, the stock row keeps only the storage (the value word, the p-lock, the LFO and CC routing, saving).
//!
//! A module's row is a stock row copied for its value class (`devices/*.toml` `[modules.templates]`), so the stock encoder logic would step it by that row's own
//! rules: on a peer-audio device it accumulates four or more counts per step with a lockout, so one detent steps nothing. The service takes the turn instead and steps the value
//! by the range the module declared (`dk_machine_param_set_range`), then stores it through the stock setter (clamped there as well).
//!
//! The rule lives in `dkcontrols` (`TurnCurve::placeholder`, applied by `KnobMotion::turn`; the same on every device; the firmware's delta of one turn event counts detents, and a fast turn arrives as a larger delta):
//!
//! - an event of 1 to 4 counts moves the value one unit, and a larger delta (a fast turn) one unit more for each further 4 counts: the stock encoder of the pages that already work
//!   takes 4 counts for a unit, so the feel of an already working device stays, while a single detent still steps;
//! - the word is a signed halfword in units of 1/256, so a declared range lies in -128 ..= 127 units (the commit and `module:check` refuse a wider one) and a full sweep is at most
//!   255 detents;
//! - the step adds whole units to the stored word as it is (a fraction a CC or LFO set stays), and a turn of no counts changes nothing;
//! - the coarse flag is ignored (the stock coarse step rounds a value to whole units, and a module row has whole units);
//! - the result is clamped to the declared range.
//!
//! The values and the declared range are the knob's raw words, unit times 256.
//!
//! This file owns the per-row storage: the declared range, the curve resolved once when the row is applied (`Steps::set`, the one place device data will plug in) and the knob's motion state.
use dkcontrols::{KnobMotion, TurnCurve};
use dkrt_sdk::limits;

/// The declared range, the curve and the motion of each parameter row (raw): set when a module's rows are applied, read by the turn. A row without an owner is never asked (the
/// owner's table says whose it is), so a row of a vacated owner is not cleared.
pub struct Steps {
    ranges: [(i32, i32); limits::PARAM_ROWS],
    curves: [TurnCurve; limits::PARAM_ROWS],
    motions: [KnobMotion; limits::PARAM_ROWS],
}

impl Steps {
    pub const fn new() -> Steps {
        Steps {
            ranges: [(0, 0); limits::PARAM_ROWS],
            curves: [TurnCurve::placeholder(); limits::PARAM_ROWS],
            motions: [KnobMotion::new(); limits::PARAM_ROWS],
        }
    }

    /// The range of parameter row `k` (counted from the first run-time row); the row's curve is resolved here, once (the placeholder until device data supplies one) and its
    /// motion starts at rest.
    pub fn set(&mut self, k: usize, min: i32, max: i32) {
        if let Some(r) = self.ranges.get_mut(k) {
            *r = (min, max);
            self.curves[k] = TurnCurve::placeholder();
            self.motions[k] = KnobMotion::new();
        }
    }

    /// The range of row `k`.
    pub fn range(&self, k: usize) -> Option<(i32, i32)> {
        self.ranges.get(k).copied()
    }

    /// The raw value of row `k` after a turn of `counts` (the coarse byte of the event) from `value`, in the row's range; `None` for a row out of the table.
    pub fn turn(&mut self, k: usize, counts: i32, coarse: bool, value: i32) -> Option<i32> {
        let (min, max) = self.range(k)?;
        let curve = self.curves.get(k)?;
        Some(
            self.motions
                .get_mut(k)?
                .turn(curve, counts, coarse, value, min, max),
        )
    }

    /// One settle tick for every row's motion; `true` when any turning-ended countdown reached 0.
    pub fn settle(&mut self) -> bool {
        let mut ended = false;
        for m in self.motions.iter_mut() {
            ended |= m.settle();
        }
        ended
    }
}

impl Default for Steps {
    fn default() -> Steps {
        Steps::new()
    }
}

#[cfg(test)]
mod tests;
