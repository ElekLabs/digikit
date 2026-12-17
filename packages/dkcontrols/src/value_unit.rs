/// The unit a value is kept in, which its [`TurnCurve`](crate::TurnCurve) decides (one rule: the unit follows the feel, the caller never declares it separately, so a stock feel
/// cannot be paired with a plain integer range).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueUnit {
    /// Module words: the knob unit times 256 (the stock roles). A range, a value and a step are all in words.
    Words,
    /// Plain integers (the digikit feels `detent`, `choice` and `switch`). A range, a value and a step are whole numbers.
    Integer,
}

impl ValueUnit {
    /// The size of one step of this unit: a stock role steps a whole knob unit (256 words), a digikit feel one integer. A cell whose range is smaller than this (and not empty)
    /// would jump to its end on the first detent, so `CellPage` refuses it ([`CellAction::BadRange`](crate::CellAction::BadRange)).
    pub const fn step(self) -> i32 {
        match self {
            ValueUnit::Words => 256,
            ValueUnit::Integer => 1,
        }
    }
}
