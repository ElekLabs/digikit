use crate::TurnStep;

/// The rule from encoder counts to the step of a value, the stock row config of one class and the multipliers of one row template: a normal and a coarse
/// [`TurnStep`], the lockout switch and the factor the counts of an event are multiplied by. One curve is resolved for a row once, when the row is registered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnCurve {
    nolock: bool,
    normal: TurnStep,
    coarse: TurnStep,
    multiplier: i32,
    coarse_multiplier: i32,
}

impl TurnCurve {
    /// `nolock`: a step does not charge the lockout bucket. `multiplier` and `coarse_multiplier`: the factor of the counts of a normal and of a coarse event.
    pub const fn new(
        nolock: bool,
        normal: TurnStep,
        coarse: TurnStep,
        multiplier: i32,
        coarse_multiplier: i32,
    ) -> TurnCurve {
        TurnCurve {
            nolock,
            normal,
            coarse,
            multiplier,
            coarse_multiplier,
        }
    }

    /// A curve for a row that has no device data: one unit (256 raw) for each count, the same coarse, and no lockout. The stock dead zone of a knob at rest still applies.
    pub const fn placeholder() -> TurnCurve {
        let part = TurnStep::new(0, 1, 1, true);
        TurnCurve::new(true, part, part, 1, 1)
    }

    pub const fn nolock(&self) -> bool {
        self.nolock
    }

    /// The part for a normal or a coarse turn.
    pub const fn part(&self, coarse: bool) -> &TurnStep {
        if coarse {
            &self.coarse
        } else {
            &self.normal
        }
    }

    /// The factor of the counts of a normal or a coarse event (the row template's words +4 and +8).
    pub const fn multiplier(&self, coarse: bool) -> i32 {
        if coarse {
            self.coarse_multiplier
        } else {
            self.multiplier
        }
    }
}

#[cfg(test)]
mod tests;
