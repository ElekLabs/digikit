//! The turn of a module's parameter row: the service owns it, the stock row keeps only the storage (the value word, the p-lock, the LFO and CC routing, saving).
//!
//! A module's row is a stock row copied for its storage (`devices/*.toml` `[modules.templates]`), so the stock encoder logic would step it by that row's own
//! rules: on a peer-audio device it accumulates four or more counts per step with a lockout, so one detent steps nothing. The service takes the turn instead and steps the value
//! by the range the module declared (`dk_machine_param_set_range`), then stores it through the stock setter (clamped there as well).
//!
//! The rule is the stock encoder filter, ported once into `dkcontrols` (docs/findings/201-stock-encoder-filter.md; `KnobMotion::turn`, one rule for every device). Its parameters are
//! device data: each role of a module parameter (`DK_ROW_*`) has a class, count factors and a word scale (`[modules.feel.roles]` of the device files, the `feel` table), resolved when the row is applied. As stock gives each parameter the config of its kind, the role chooses the feel, not the stock row the module row copies. The service passes the raw counts of the event
//! and its coarse byte (event +0x14) and ticks the motions once for every 100 ms of `dk_time_blocks`:
//!
//! - counts collect into steps (a part-step turn carries over), a fast turn raises a velocity that multiplies the next steps and decays on the tick, and a knob at rest or after a step
//!   swallows the first few counts (the stock dead zone and lockout);
//! - the coarse byte picks the coarse part and the coarse factor of the counts;
//! - the value is the knob's raw word (unit times 256, a signed halfword, so a declared range lies in -128 ..= 127 units: the commit and `module:check` refuse a wider one). A class
//!   steps in the units of the stock row's value; the curve's word scale (one conversion, in `dkcontrols`) makes them module words: 1 where the stock row holds words, 256 for the
//!   sample slot (a stock row of whole slots), so a slot step is one slot and tune's fine step stays 1/256. The step
//!   is added to the stored word as it is (a fraction a CC or LFO set stays), a turn of no counts changes nothing, and the result saturates at the declared range.
//!
//! This file owns the per-row storage: the declared range, the curve resolved once when the row is applied (`Steps::set`, the one place device data plugs in; `Steps::set_legacy` the named legacy path) and the knob's motion state.
use dkcontrols::{KnobMotion, TurnCurve};
use dkrt_sdk::limits;

/// A device or a role the feel table does not have: the row it was asked for cannot be stepped.
#[derive(Debug, PartialEq, Eq)]
pub struct FeelMissing {
    pub device: u32,
    pub row: u32,
}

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

    /// The range of parameter row `k` (counted from the first run-time row) and its role `row` (the `DK_ROW_*` value the module chose; the tune slot is `DK_ROW_TUNE`) on
    /// `device`: the row's curve is resolved here, once, from the device data (`feel`) and its motion starts at rest. A device without feel data or a role past its table is
    /// `Err(FeelMissing)` and the row stays as it was (`patchkit gen` refuses such a device, so it is a fault, not a case to step on).
    pub fn set(
        &mut self,
        k: usize,
        min: i32,
        max: i32,
        device: u32,
        row: u32,
    ) -> Result<(), FeelMissing> {
        let curve = crate::feel::curve(device, row).ok_or(FeelMissing { device, row })?;
        self.set_curve(k, min, max, curve);
        Ok(())
    }

    /// The range of row `k` stepped by the legacy curve (`TurnCurve::placeholder`: one unit for each count, no lockout), the one a row had before the device feel data existed. It is
    /// the named path of the host test that has no device (`Machines::set_range_for_test`); a loaded module's row never takes it.
    pub fn set_legacy(&mut self, k: usize, min: i32, max: i32) {
        self.set_curve(k, min, max, TurnCurve::placeholder());
    }

    fn set_curve(&mut self, k: usize, min: i32, max: i32, curve: TurnCurve) {
        if let Some(r) = self.ranges.get_mut(k) {
            *r = (min, max);
            self.curves[k] = curve;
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
