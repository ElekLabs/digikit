use crate::TurnStep;

/// The rule from encoder counts to the step of a value: a normal and a coarse [`TurnStep`] and two flags. One curve is resolved for a row once, when the row is registered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnCurve {
    nolock: bool,
    x256: bool,
    normal: TurnStep,
    coarse: TurnStep,
}

impl TurnCurve {
    pub const fn new(nolock: bool, x256: bool, normal: TurnStep, coarse: TurnStep) -> TurnCurve {
        TurnCurve {
            nolock,
            x256,
            normal,
            coarse,
        }
    }

    /// The rule of the machines service before device data supplies curves: counts 1 to 4 are one unit (256 raw), one unit more for each further 4, and the coarse part is
    /// the normal one (a module row has whole units, so the stock coarse rounding has nothing to do).
    pub const fn placeholder() -> TurnCurve {
        let part = TurnStep::new(256, 4, 256);
        TurnCurve::new(false, false, part, part)
    }

    pub const fn nolock(&self) -> bool {
        self.nolock
    }

    pub const fn x256(&self) -> bool {
        self.x256
    }

    /// The part for a normal or a coarse turn.
    pub const fn part(&self, coarse: bool) -> &TurnStep {
        if coarse {
            &self.coarse
        } else {
            &self.normal
        }
    }
}

#[cfg(test)]
mod tests;
