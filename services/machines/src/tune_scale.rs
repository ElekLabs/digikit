//! A tune-role parameter on the stock TUNE slot: the stock word and the unit the module declared it in.
//!
//! A module declares its pitch parameter in its own units (`DK_ROLE_TUNE`: 3/8 of a semitone for each unit, the declared neutral at 64, so 0 to 127 is -24 to +23.6 semitones), and
//! the service maps it onto the stock TUNE knob, whose word counts one semitone for each unit around 64. The module sees its own units whatever the device stores: this converts the
//! stock word into the declared range for the page frame a module reads. The conversion is for display and may lose a fraction of a unit.

/// The stock TUNE word's neutral, raw (64 units of 1/256).
const NEUTRAL: i64 = 64 * 256;
/// Declared units for one stock unit: a stock unit is a semitone, a declared unit 3/8 of one.
const NUM: i64 = 8;
const DEN: i64 = 3;

/// The declared range of the parameter the stock TUNE word stands for (raw).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TuneScale {
    min: i32,
    max: i32,
}

/// `v * num / den`, rounded to the nearest, halves away from zero.
fn scaled(v: i64, num: i64, den: i64) -> i64 {
    let n = v * num;
    if n >= 0 {
        (n + den / 2) / den
    } else {
        (n - den / 2) / den
    }
}

impl TuneScale {
    pub const fn new(min: i32, max: i32) -> Self {
        TuneScale { min, max }
    }

    /// The word the module reads for the stock word `stock`: around the same neutral, in declared units, within the declared range.
    pub fn to_declared(&self, stock: i32) -> i32 {
        let stock = stock as i16 as i64;
        let declared = NEUTRAL + scaled(stock - NEUTRAL, NUM, DEN);
        declared
            .max(self.min as i64)
            .min(self.max.max(self.min) as i64) as i32
    }

    /// The stock word for a declared word (the inverse, within the stock row's halfword).
    pub fn to_stock(&self, declared: i32) -> i32 {
        let stock = NEUTRAL + scaled(declared as i64 - NEUTRAL, DEN, NUM);
        stock.max(i16::MIN as i64).min(i16::MAX as i64) as i32
    }
}

#[cfg(test)]
mod tests;
