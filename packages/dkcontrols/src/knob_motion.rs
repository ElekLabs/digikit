use crate::TurnCurve;

/// The bucket a knob starts in, as the stock encoder state does.
const BUCKET_START: i32 = 0x30;

/// The turning state of one knob: what the next turn needs of the ones before it. The owner of every per-knob field; a turn is a method on it.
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
            bucket: BUCKET_START,
        }
    }

    /// Turning-ended countdown (settle calls left), 0 at rest.
    pub const fn stamp(&self) -> u32 {
        self.stamp
    }

    pub const fn touch(&self) -> u32 {
        self.touch
    }

    pub const fn velocity(&self) -> i32 {
        self.velocity
    }

    pub const fn residue(&self) -> i32 {
        self.residue
    }

    pub const fn bucket(&self) -> i32 {
        self.bucket
    }

    /// The raw `value` (a signed halfword) after a turn of `counts` signed counts by `curve`, clamped to `min ..= max`. The step is added to the stored word as it is (a fraction
    /// a CC or LFO set stays), and no counts leave the word as it is. The placeholder curve keeps no state, so the turn does not arm the stamp.
    pub fn turn(
        &mut self,
        curve: &TurnCurve,
        counts: i32,
        coarse: bool,
        value: i32,
        min: i32,
        max: i32,
    ) -> i32 {
        let word = value as i16 as i32;
        if counts == 0 {
            return word;
        }
        let next = word.saturating_add(curve.part(coarse).delta(counts));
        // no `clamp`: its assertion on the bounds would put a panic path into the service file
        next.max(min).min(max.max(min))
    }

    /// One tick of the turning-ended countdown; `true` when it reaches 0 on this call. The placeholder turn never arms it, so this returns `false` until the design-system
    /// session's filter replaces the placeholder.
    pub fn settle(&mut self) -> bool {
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
