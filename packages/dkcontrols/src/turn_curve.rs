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
    word_scale: i32,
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
            word_scale: 1,
        }
    }

    /// The module words one output unit of the stock row is worth. The stock filter's output is in the units of the stock row's value (`TurnStep::x256` scales it to a word where the
    /// row holds one); a module's word is always the knob unit times 256, so a stock row that holds whole units (the sample slot) takes 256 here, one that holds words takes 1 (the default).
    pub const fn with_word_scale(mut self, word_scale: i32) -> TurnCurve {
        self.word_scale = word_scale;
        self
    }

    /// A curve for a row that has no device data: one unit (256 raw) for each count, the same coarse, and no lockout. The stock dead zone of a knob at rest still applies.
    pub const fn placeholder() -> TurnCurve {
        let part = TurnStep::new(0, 1, 1, true);
        TurnCurve::new(true, part, part, 1, 1)
    }

    /// The feel of a small integer range (0 to 16): one unit per count, no velocity ratchet and no lockout, so a fast turn moves one step per detent; pushed, 4 per detent
    /// (a digikit default, the stock roles have no small-integer feel **[O]**).
    pub const fn detent() -> TurnCurve {
        TurnCurve::new(
            true,
            TurnStep::new(0, 1, 1, false),
            TurnStep::new(0, 1, 4, false),
            1,
            1,
        )
    }

    /// The feel of a choice: one step per `counts` counts (the stepper classes of finding 201 use several), clamped, no ratchet, the same pushed (a digikit default **[O]**).
    pub const fn choice(counts: i32) -> TurnCurve {
        let part = TurnStep::new(0, counts, 1, false);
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

    /// The module words one output unit of the stock row is worth (1: the row holds words).
    pub const fn word_scale(&self) -> i32 {
        self.word_scale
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
