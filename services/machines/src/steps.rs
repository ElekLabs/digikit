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
//! Two additive features sit on that turn, both UI state of the service (never saved, gone when the row is released):
//!
//! - the turn scale (`dk_machine_param_set_turn_scale`): a page sets, per track and row, how many raw words one emitted step is worth. It scales what the filter emits, in the ratio
//!   of the scale to the row's own step (what its role emits for one step: 256 for a row that steps in whole units), so the stock feel (dead zone, acceleration, lockout, the coarse
//!   turn) is the same at every scale and only the size changes;
//! - the bound (`dk_machine_param_set_bound`): a module declares once that one row stays at least a gap below another. The turn is held against the partner's stored word, which
//!   the caller reads at the moment of the turn. A word that already breaks the bound is never rewritten: a turn moves it only towards the valid range.
//!
//! This file owns the per-row storage: the declared range, the curve resolved once when the row is applied (`Steps::set`, the one place device data plugs in), the knob's motion
//! state, the scales of the rows and the bounds between them.
use dkcontrols::{KnobMotion, TurnCurve};
use dkrt_sdk::limits;

/// The tracks a scale is kept for (`paramapi::TRACKS`).
pub const TRACKS: usize = crate::paramapi::TRACKS as usize;

/// What the bound of one row says: its partner (a row of the same module; `NO_PARTNER` for none), whether this row is the upper of the two, and the smallest gap in raw words.
#[derive(Clone, Copy)]
pub struct Bound {
    partner: u8,
    upper: bool,
    gap: u16,
}

const NO_PARTNER: u8 = u8::MAX;
const NONE: Bound = Bound {
    partner: NO_PARTNER,
    upper: false,
    gap: 0,
};

impl Bound {
    /// The partner's row (counted from the first run-time row).
    pub const fn partner(&self) -> usize {
        self.partner as usize
    }

    /// The word after a turn from `from` to `to`, held against the partner's word: a turn may not cross the gap, and a word already past it only moves towards the valid side. The
    /// words are halfwords and the gap is below 32768, so the sums cannot overflow.
    fn hold(&self, partner: i32, from: i32, to: i32) -> i32 {
        let gap = self.gap as i32;
        if self.upper {
            let limit = partner + gap;
            if to >= limit {
                to
            } else {
                limit.min(from.max(to))
            }
        } else {
            let limit = partner - gap;
            if to <= limit {
                to
            } else {
                limit.max(from.min(to))
            }
        }
    }
}

/// The declared range, the curve and the motion of each parameter row (raw): set when a module's rows are applied, read by the turn. A row without an owner is never asked (the
/// owner's table says whose it is), so a row of a vacated owner is not cleared.
pub struct Steps {
    ranges: [(i32, i32); limits::PARAM_ROWS],
    curves: [TurnCurve; limits::PARAM_ROWS],
    motions: [KnobMotion; limits::PARAM_ROWS],
    /// The turn scale of each track and row in raw words per step; 0 is the default (the row's own step).
    scales: [u8; TRACKS * limits::PARAM_ROWS],
    bounds: [Bound; limits::PARAM_ROWS],
}

impl Steps {
    pub const fn new() -> Steps {
        Steps {
            ranges: [(0, 0); limits::PARAM_ROWS],
            curves: [TurnCurve::placeholder(); limits::PARAM_ROWS],
            motions: [KnobMotion::new(); limits::PARAM_ROWS],
            scales: [0; TRACKS * limits::PARAM_ROWS],
            bounds: [NONE; limits::PARAM_ROWS],
        }
    }

    /// The range of parameter row `k` (counted from the first run-time row) and its role `row` (the `DK_ROW_*` value the module chose; the tune slot is `DK_ROW_TUNE`) on
    /// `device`: the row's curve is resolved here, once, from the device data (`feel`; the placeholder for a device without feel data, which `patchkit gen` refuses for a real
    /// device) and its motion starts at rest.
    pub fn set(&mut self, k: usize, min: i32, max: i32, device: u32, row: u32) {
        if let Some(r) = self.ranges.get_mut(k) {
            *r = (min, max);
            self.curves[k] = crate::feel::curve(device, row).unwrap_or(TurnCurve::placeholder());
            self.motions[k] = KnobMotion::new();
        }
    }

    /// The range of row `k`.
    pub fn range(&self, k: usize) -> Option<(i32, i32)> {
        self.ranges.get(k).copied()
    }

    /// Row `k` is given up (its module unloads): the turn scales of its tracks are back to the default and its bound is gone. The partner is a row of the same module, given up with it.
    pub fn release(&mut self, k: usize) {
        for t in (0..self.scales.len()).step_by(limits::PARAM_ROWS) {
            if let Some(s) = self.scales.get_mut(t + k) {
                *s = 0;
            }
        }
        if let Some(b) = self.bounds.get_mut(k) {
            *b = NONE;
        }
    }

    /// The raw words one emitted step of row `k` is worth by default (its own step: the normal part's step of the role's curve, in module words); at least 1.
    pub fn own_step(&self, k: usize) -> i32 {
        let Some(curve) = self.curves.get(k) else {
            return 1;
        };
        let part = curve.part(false);
        let unit = if part.x256() { 256 } else { 1 };
        (part
            .step()
            .wrapping_mul(unit)
            .wrapping_mul(curve.word_scale()))
        .max(1)
    }

    /// Set the turn scale of row `k` on `track` to `raw` words per step: 1 up to the row's own step (a scale that is the own step is the default, and a row whose own step is above 255
    /// has no finer setting this table can hold). `false` for a value out of that or a track or row out of the table.
    pub fn set_scale(&mut self, track: usize, k: usize, raw: u32) -> bool {
        let own = self.own_step(k) as u32;
        let stored = if raw == own { 0 } else { raw as u8 };
        if raw == 0 || raw > own || (raw != own && raw > u8::MAX as u32) || k >= limits::PARAM_ROWS
        {
            return false;
        }
        match self.scales.get_mut(track * limits::PARAM_ROWS + k) {
            Some(s) => {
                *s = stored;
                true
            }
            None => false,
        }
    }

    /// The turn scale of row `k` on `track` in raw words per step (the row's own step when none was set).
    pub fn scale(&self, track: usize, k: usize) -> i32 {
        match self.scales.get(track * limits::PARAM_ROWS + k) {
            Some(&s) if s != 0 => s as i32,
            _ => self.own_step(k),
        }
    }

    /// Declare that row `lower` stays at least `gap` raw words below row `upper`. `false` (nothing changed) for rows out of the table, the same row, a row already bound or a gap past
    /// a halfword.
    pub fn set_bound(&mut self, lower: usize, upper: usize, gap: u32) -> bool {
        let n = self.bounds.len();
        if lower == upper
            || gap > i16::MAX as u32
            || lower >= n
            || upper >= n
            || self.bounds[lower].partner != NO_PARTNER
            || self.bounds[upper].partner != NO_PARTNER
        {
            return false;
        }
        let gap = gap as u16;
        self.bounds[lower] = Bound {
            partner: upper as u8,
            upper: false,
            gap,
        };
        self.bounds[upper] = Bound {
            partner: lower as u8,
            upper: true,
            gap,
        };
        true
    }

    /// The bound of row `k`, if the module declared one.
    pub fn bound(&self, k: usize) -> Option<Bound> {
        self.bounds
            .get(k)
            .copied()
            .filter(|b| b.partner != NO_PARTNER)
    }

    /// The raw value of row `k` on `track` after a turn of `counts` (the coarse byte of the event) from `value`, in the row's range; `None` for a row out of the table. The filter
    /// runs as stock; what it emits is scaled to the track's turn scale of the row, and the result is held against `partner`, the stored word of the bound's other row (`None`: no
    /// bound, or the caller could not read it).
    pub fn turn(
        &mut self,
        k: usize,
        track: usize,
        counts: i32,
        coarse: bool,
        value: i32,
        partner: Option<i32>,
    ) -> Option<i32> {
        let (min, max) = self.range(k)?;
        let curve = self.curves.get(k)?;
        let word = value as i16 as i32;
        let moved = self
            .motions
            .get_mut(k)?
            .turn(curve, counts, coarse, word, i32::MIN, i32::MAX);
        let mut delta = moved.wrapping_sub(word);
        if delta == 0 {
            // a turn that emits nothing (no counts, a swallowed event, a part step) leaves the word as it is, the range and the bound included
            return Some(word);
        }
        let scale = self.scale(track, k);
        let own = self.own_step(k);
        if scale != own {
            delta = delta.wrapping_mul(scale).wrapping_div(own);
        }
        let mut next = word.wrapping_add(delta);
        if let (Some(b), Some(p)) = (self.bound(k), partner) {
            next = b.hold(p as i16 as i32, word, next);
        }
        Some(next.min(max).max(min))
    }

    /// Row `k`'s knob at rest again, for a test that turns the same row more than once (the dead zone applies at rest).
    #[cfg(test)]
    pub(crate) fn set_for_test_motion(&mut self, k: usize) {
        self.motions[k] = KnobMotion::new();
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
