//! The turn of a module's parameter row: the service owns it, the stock row keeps only the storage (the value word, the p-lock, the LFO and CC routing, saving).
//!
//! A module's row is a stock row copied for its storage (`devices/*.toml` `[modules.templates]`), so the stock encoder logic would step it by that row's own
//! rules: on a peer-audio device it accumulates four or more counts per step with a lockout, so one detent steps nothing. The service takes the turn instead and steps the value
//! by the range the module declared (`min` and `max` of its parameter table), then stores it through the stock setter (clamped there as well).
//!
//! The rule is the stock encoder filter, ported once into `dkcontrols` (docs/findings/201-stock-encoder-filter.md; `KnobMotion::turn`, one rule for every device). Its parameters are
//! device data: each role of a module parameter (`DK_ROW_*`) has a class, count factors and a word scale (`[modules.feel.roles]` of the device files, the `feel` table), resolved when the row is applied. As stock gives each parameter the config of its kind, the role chooses the feel, not the stock row the module row copies. The service passes the raw counts of the event
//! and its coarse byte (event +0x14) and the block clock reading (`dk_time_blocks`), which each motion counts its 100 ms settle periods from:
//!
//! - counts collect into steps (a part-step turn carries over), a fast turn raises a velocity that multiplies the next steps and decays on the tick, and a knob at rest or after a step
//!   swallows the first few counts (the stock dead zone and lockout);
//! - the coarse byte picks the coarse part and the coarse factor of the counts;
//! - the value is the knob's raw word (unit times 256, a signed halfword, so a declared range lies in -128 ..= 127 units: the commit and `module:check` refuse a wider one). A class
//!   steps in the units of the stock row's value; the curve's word scale (one conversion, in `dkcontrols`) makes them module words: 1 where the stock row holds words, 256 for the
//!   sample slot (a stock row of whole slots), so a slot step is one slot and tune's fine step stays 1/256. The step
//!   is added to the stored word as it is (a fraction a CC or LFO set stays), a turn of no counts changes nothing, and the result saturates at the declared range.
//!
//! Two additive features sit on that turn:
//!
//! - the bound (`above` and `min_gap` of a parameter entry): a module declares once that one row stays at least a gap below another. Two bytes of the row's limit hold it (the partner's row and
//!   the gap in raw words, 0 for none), and the turn reads them where it already clamps: the partner's stored word, which the caller reads at the moment of the turn, moves the
//!   limit of the row (a lower row's top, an upper row's bottom), and a word that already breaks the bound is never rewritten, so a turn only moves it towards the valid side. The bound holds knob turns only: a value set another way (a p-lock, an LFO, a CC, an old project) can cross it, and what then plays is the module's rule;
//! - the turn scale (`dk_machine_page_set_turn_scale`): the page on the screen sets, while it draws, how many raw words one emitted step is worth for each of its eight encoders.
//!   It scales what the filter emits, in the ratio of the scale to the row's own step (what its role emits for one step: 256 for a row that steps in whole units), so the stock feel
//!   (dead zone, acceleration, lockout, the coarse turn) is the same at every scale and only the size changes. It is the state of that one page (16 bytes): every draw of the
//!   machine page starts it over (`clear_page`) and the page sets it again, so a page, track or machine that changes, or a module that goes, never leaves one behind. A row whose own
//!   step is smaller than the scale steps by its own.
//!
//! This file owns the per-row storage: the declared range with its bound (a row that is given up keeps what it had: the next module that takes it sets it over), the curve resolved once when the row is applied (`KnobTurns::set`, the one place device data plugs in; a row never set has no curve and is not stepped), the
//! knob's motion state and the scale of the page on the screen.
use dkcontrols::{KnobMotion, TurnCurve};
use dkrt_sdk::limits;

/// What `dk_machine_page_set_turn_scale` answers without a service (`DK_PARAM_E_STATE` of <dk/platform/param.h>).
pub const E_STATE: i32 = -0x10001;
/// What it answers for an encoder out of the page or a scale out of range (`DK_PARAM_E_ARG`).
pub const E_ARG: i32 = -0x10002;

/// The encoders of a page.
pub const ENCODERS: usize = 8;

/// The limit of a row on its stored raw word: the declared range (a signed halfword, so -128 ..= 127 units) and the bound to its partner. A row whose `gap` is 0 has no
/// bound; the lower of the two has the partner above it in the table (a module declares the lower row first).
#[derive(Clone, Copy)]
struct Limit {
    min: i16,
    max: i16,
    partner: u8,
    gap: u8,
}

const NO_LIMIT: Limit = Limit {
    min: 0,
    max: 0,
    partner: 0,
    gap: 0,
};

/// A device or a role the feel table does not have: the row it was asked for cannot be stepped.
#[derive(Debug, PartialEq, Eq)]
pub struct FeelMissing {
    pub device: u32,
    pub row: u32,
}

/// The declared range, the curve and the motion of each parameter row (raw), and the turn scale of the page on the screen: set when a module's rows are applied, read by the turn. A row
/// without an owner is never asked (the owner's table says whose it is), so a row of a vacated owner is not cleared.
pub struct KnobTurns {
    limits: [Limit; limits::PARAM_ROWS],
    curves: [Option<TurnCurve>; limits::PARAM_ROWS],
    motions: [KnobMotion; limits::PARAM_ROWS],
    /// The turn scale of each encoder of the page on the screen in raw words per step (0: the row's own step).
    page_scales: [u16; ENCODERS],
}

impl KnobTurns {
    pub const fn new() -> KnobTurns {
        KnobTurns {
            limits: [NO_LIMIT; limits::PARAM_ROWS],
            curves: [None; limits::PARAM_ROWS],
            motions: [KnobMotion::new(); limits::PARAM_ROWS],
            page_scales: [0; ENCODERS],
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
        let curve = dkcontrols::feel::curve(device, row).ok_or(FeelMissing { device, row })?;
        if let Some(l) = self.limits.get_mut(k) {
            // the range lies in a signed halfword: the commit refused any other
            *l = Limit {
                min: min as i16,
                max: max as i16,
                partner: 0,
                gap: 0,
            };
            self.curves[k] = Some(curve);
            self.motions[k] = KnobMotion::new();
        }
        Ok(())
    }

    /// The range of row `k`.
    pub fn range(&self, k: usize) -> Option<(i32, i32)> {
        self.limits.get(k).map(|l| (l.min as i32, l.max as i32))
    }

    /// The raw words one emitted step of row `k` is worth by default (its own step: the normal part's step of the role's curve, in module words); at least 1.
    pub fn own_step(&self, k: usize) -> i32 {
        let Some(Some(curve)) = self.curves.get(k) else {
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

    /// Declare that row `lower` stays at least `gap` raw words below row `upper`. The commit checked the pair (`lower` below `upper`, neither bound already, a gap of 1 to 255), so
    /// this only writes it.
    pub fn set_bound(&mut self, lower: usize, upper: usize, gap: u8) {
        self.limits[lower].partner = upper as u8;
        self.limits[lower].gap = gap;
        self.limits[upper].partner = lower as u8;
        self.limits[upper].gap = gap;
    }

    /// The row row `k` is bound to, if the module declared one.
    pub fn partner(&self, k: usize) -> Option<usize> {
        self.limits
            .get(k)
            .filter(|l| l.gap != 0)
            .map(|l| l.partner as usize)
    }

    /// A page is drawn on the machine page: every turn scale is back to the default, and the page sets its own while it draws.
    pub fn clear_page(&mut self) {
        self.page_scales = [0; ENCODERS];
    }

    /// Set the turn scale of `encoder` of the page on the screen to `raw` words per step, 1 to 256 (a row steps by the smaller of that and its own step). `false` (nothing changed)
    /// for an encoder out of the page or a value out of that.
    pub fn set_scale(&mut self, encoder: usize, raw: u32) -> bool {
        match self.page_scales.get_mut(encoder) {
            Some(s) if (1..=256).contains(&raw) => {
                *s = raw as u16;
                true
            }
            _ => false,
        }
    }

    /// The raw value of row `k` after a turn of `counts` (the coarse byte of the event) at `encoder` from `value` at the block clock reading `now` (`dk_time_blocks`: the row's motion settles itself from it), in the row's range; `None` for a row out of the table. The filter
    /// runs as stock; what it emits is scaled to the page's turn scale of the row, and the result is clamped by the range and the bound: `partner` is the stored word of the bound's
    /// other row (`None`: no bound, or the caller could not read it). `None` also for an `encoder` outside the page's eight: nothing is stepped, so no turn escapes the scale or the bound (the one caller leaves such an event to the stock path before it asks).
    pub fn turn(
        &mut self,
        k: usize,
        encoder: usize,
        now: u32,
        (counts, coarse): (i32, bool),
        value: i32,
        partner: Option<i32>,
    ) -> Option<i32> {
        let limit = *self.limits.get(k)?;
        let curve = self.curves.get(k)?.as_ref()?;
        let page_scale = *self.page_scales.get(encoder)? as i32;
        let word = value as i16 as i32;
        let moved =
            self.motions
                .get_mut(k)?
                .turn(now, curve, counts, coarse, word, i32::MIN..=i32::MAX);
        let mut delta = moved.wrapping_sub(word);
        if delta == 0 {
            // a turn that emits nothing (no counts, a swallowed event, a part step) leaves the word as it is, the range and the bound included
            return Some(word);
        }
        let own = self.own_step(k);
        let scale = page_scale.min(own);
        if scale != 0 && scale != own {
            delta = delta.wrapping_mul(scale).wrapping_div(own);
        }
        let (mut min, mut max) = (limit.min as i32, limit.max as i32);
        if let (true, Some(p)) = (limit.gap != 0, partner) {
            // the partner's word moves the limit of this row, but a word already past it holds: it may only be turned back
            let (p, gap) = (p as i16 as i32, limit.gap as i32);
            if (limit.partner as usize) > k {
                max = max.min((p - gap).max(word));
            } else {
                min = min.max((p + gap).min(word));
            }
        }
        Some(word.wrapping_add(delta).min(max).max(min))
    }
}

impl Default for KnobTurns {
    fn default() -> KnobTurns {
        KnobTurns::new()
    }
}

#[cfg(test)]
mod tests;
