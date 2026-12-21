use crate::TurnCurve;

/// The digikit feels of a cell that have no stock role (`DK_FEEL_DETENT`, `DK_FEEL_CHOICE`, `DK_FEEL_SWITCH` of <dk/ui/controls/focus.h>, which declares them): the one map from the
/// C word to the curve, so the glue of a `dk_cell` and a host player resolve a feel the same way.
pub const FEEL_DETENT: u32 = 0x100;
pub const FEEL_CHOICE: u32 = 0x101;
pub const FEEL_SWITCH: u32 = 0x102;

/// The counts one step of a choice takes (`DK_FEEL_CHOICE`: one step per three detents).
const CHOICE_COUNTS: i32 = 3;

/// The curve of a digikit feel, or `None` for a word that is not one (a stock `DK_ROW_*` role resolves through the device files' feel tables, finding 201, which the caller has).
pub fn curve_of_feel(feel: u32) -> Option<TurnCurve> {
    if feel == FEEL_DETENT {
        Some(TurnCurve::detent())
    } else if feel == FEEL_CHOICE {
        Some(TurnCurve::choice(CHOICE_COUNTS))
    } else if feel == FEEL_SWITCH {
        Some(TurnCurve::switch())
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
