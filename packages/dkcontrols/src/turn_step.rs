/// One part (normal or coarse) of a [`TurnCurve`](crate::TurnCurve): `counts * accel / 256` scaled counts, one step for each `divisor` of them (rounded up), `step` raw
/// units to the value for each step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnStep {
    accel: i32,
    divisor: i32,
    step: i32,
}

impl TurnStep {
    pub const fn new(accel: i32, divisor: i32, step: i32) -> TurnStep {
        TurnStep {
            accel,
            divisor,
            step,
        }
    }

    /// The acceleration of the raw counts, x256 (256 leaves them as they are).
    pub const fn accel(&self) -> i32 {
        self.accel
    }

    /// The scaled counts that make one step.
    pub const fn divisor(&self) -> i32 {
        self.divisor
    }

    /// The raw units one step adds.
    pub const fn step(&self) -> i32 {
        self.step
    }

    /// The signed raw delta of an event of `counts` counts: no counts are no delta, otherwise `ceil(|counts| * accel / 256 / divisor)` steps with the sign of `counts`.
    pub fn delta(&self, counts: i32) -> i32 {
        let scaled = (counts.unsigned_abs() as i64).saturating_mul(self.accel as i64) / 256;
        let divisor = (self.divisor as i64).max(1);
        let steps = (scaled + divisor - 1) / divisor;
        let steps = steps.min(i32::MAX as i64) as i32;
        let magnitude = steps.saturating_mul(self.step);
        if counts < 0 {
            -magnitude
        } else {
            magnitude
        }
    }
}

#[cfg(test)]
mod tests;
