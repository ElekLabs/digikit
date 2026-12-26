/// One part (normal or coarse) of a [`TurnCurve`](crate::TurnCurve), the `(p0, div, step)` triple of the stock row config and its output unit: `accel` feeds the
/// velocity ratchet, `divisor` counts make one step, `step` is the units of one step, and `x256` multiplies the output by 256 (a whole unit of a 1/256 word).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnStep {
    accel: i32,
    divisor: i32,
    step: i32,
    x256: bool,
}

impl TurnStep {
    pub const fn new(accel: i32, divisor: i32, step: i32, x256: bool) -> TurnStep {
        TurnStep {
            accel,
            divisor,
            step,
            x256,
        }
    }

    /// The same part with its output left in the units of the row, not scaled to a word.
    pub(crate) const fn without_x256(mut self) -> TurnStep {
        self.x256 = false;
        self
    }

    /// The velocity gain: a turn of more than one step adds `accel * steps / 8` to the velocity.
    pub const fn accel(&self) -> i32 {
        self.accel
    }

    /// The counts that make one step (the residue carries the counts of a part-step turn).
    pub const fn divisor(&self) -> i32 {
        self.divisor
    }

    /// The units one step adds.
    pub const fn step(&self) -> i32 {
        self.step
    }

    /// The output is multiplied by 256.
    pub const fn x256(&self) -> bool {
        self.x256
    }
}
