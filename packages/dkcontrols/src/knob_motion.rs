use crate::TurnCurve;

/// The bucket a knob starts in and refills to, as the stock encoder state does.
const BUCKET_REST: i32 = 48;
/// An event emits only when the bucket is at or below this; otherwise it is swallowed.
const BUCKET_OPEN: i32 = 24;
/// What a step adds to the bucket on a row that locks.
const BUCKET_CHARGE: i32 = 48;
/// What a swallowed count drains from the bucket.
const BUCKET_DRAIN: i32 = 3;
/// The settle calls the turning-ended countdown runs for after a turn (40 of 100 ms, as the stock stamp: 4 s).
const STAMP_TURN: u32 = 40;

/// The turning state of one knob, the stock encoder filter (finding 201): what the next turn needs of the ones before it. The owner of every per-knob field; a turn
/// and a settle tick are methods on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnobMotion {
    stamp: u32,
    touch: u32,
    velocity: i32,
    residue: i32,
    bucket: i32,
}

impl KnobMotion {
    /// A knob at rest, in the bucket the stock state starts in (48).
    pub const fn new() -> KnobMotion {
        KnobMotion {
            stamp: 0,
            touch: 0,
            velocity: 0,
            residue: 0,
            bucket: BUCKET_REST,
        }
    }

    /// Turning-ended countdown (settle calls left), 0 at rest.
    pub const fn stamp(&self) -> u32 {
        self.stamp
    }

    /// The stock touch word; only the FUNC-held mode sets it, so it stays 0 here.
    pub const fn touch(&self) -> u32 {
        self.touch
    }

    /// The speed ratchet: a multiplier of the steps, raised by fast turns and decayed by every settle tick.
    pub const fn velocity(&self) -> i32 {
        self.velocity
    }

    /// The counts of a part-step turn, carried to the next event of the same direction.
    pub const fn residue(&self) -> i32 {
        self.residue
    }

    /// The lockout bucket: events emit at 24 or below, a step on a locking row adds 48, each settle tick adds 1 below 48.
    pub const fn bucket(&self) -> i32 {
        self.bucket
    }

    /// The `value` (an `i32`, in the [unit](crate::ValueUnit) of `curve`) after a turn of `counts` signed counts by `curve`, saturated to `min ..= max` as the stock `ParameterSet::vfunc_8` does. A turn
    /// that emits nothing (no counts, a swallowed event, a part step) leaves the word as it is. The step is added to the stored word as it is (a fraction a CC or LFO set stays).
    pub fn turn(
        &mut self,
        curve: &TurnCurve,
        counts: i32,
        coarse: bool,
        value: i32,
        min: i32,
        max: i32,
    ) -> i32 {
        let word = value;
        if counts == 0 {
            return word;
        }
        let out = self.filter(curve, counts, coarse);
        if out == 0 {
            return word;
        }
        // no `clamp`: its assertion on the bounds would put a panic path into the service file
        word.saturating_add(out).min(max).max(min)
    }

    /// The stock filter on one event: the units to add to the value, 0 for none. Every integer step saturates or wraps (a service has no panic path).
    fn filter(&mut self, curve: &TurnCurve, counts: i32, coarse: bool) -> i32 {
        let part = curve.part(coarse);
        let delta = counts.saturating_mul(curve.multiplier(coarse));
        let sign = delta.signum();
        self.stamp = STAMP_TURN;
        if coarse || self.velocity.signum() != sign {
            self.velocity = 0;
        }
        if self.residue.signum() != sign {
            self.residue = 0;
        }
        if curve.dead_zone() && self.bucket > BUCKET_OPEN {
            // swallowed: the counts drain the bucket and are not added to the residue
            let drain = (delta.unsigned_abs().min(i32::MAX as u32 / 3) as i32) * BUCKET_DRAIN;
            self.bucket = self.bucket.saturating_sub(drain).max(0);
            return 0;
        }
        let acc = self.residue.saturating_add(delta);
        self.residue = acc;
        let quotient = if part.divisor() == 0 {
            0
        } else {
            acc.wrapping_div(part.divisor())
        };
        let steps = part.step().saturating_mul(quotient);
        let gain = self.velocity.unsigned_abs().max(1).min(i32::MAX as u32) as i32;
        let out = gain.saturating_mul(steps);
        if steps.unsigned_abs() > 1 || self.velocity.unsigned_abs() > 1 {
            // the product truncates toward 0, as the stock rounding of a negative
            self.velocity = self
                .velocity
                .saturating_add(part.accel().saturating_mul(steps) / 8);
        }
        if out == 0 {
            return 0;
        }
        self.residue = 0;
        if !curve.nolock() {
            self.bucket = self.bucket.saturating_add(BUCKET_CHARGE);
        }
        let words = if part.x256() {
            out.saturating_mul(256)
        } else {
            out
        };
        words.saturating_mul(curve.word_scale())
    }

    /// One 100 ms tick: the velocity decays by 2/3 (truncating), the bucket refills by 1 up to 48, and the turning-ended countdown runs; `true` when the countdown
    /// reaches 0 on this call.
    pub fn settle(&mut self) -> bool {
        self.velocity = self.velocity.saturating_mul(2) / 3;
        if self.bucket < BUCKET_REST {
            self.bucket += 1;
        }
        if self.stamp == 0 {
            return false;
        }
        self.stamp -= 1;
        self.stamp == 0
    }
}

impl Default for KnobMotion {
    fn default() -> KnobMotion {
        KnobMotion::new()
    }
}

#[cfg(test)]
mod tests;
