//! Whether a knob of the device is a choice (a list, a picker, on or off) and not a number, from what the firmware itself holds of it: how its encoder
//! turns it, and its range (docs/design/snapshots.md "Choices").
use dkrt_abi::parameter::ParameterRange;

/// One unit of a knob's raw value, the part that the firmware shows.
const UNIT: i32 = 0x100;

/// `steps`: whether the firmware's encoder steps the knob as a list (the feel that holds after each step), `None` when the firmware says nothing of it. Not
/// known is a choice: one switch harms less than a run through all options. A range of one unit is two states with nothing between them.
pub(crate) fn is_choice(steps: Option<bool>, range: &ParameterRange) -> bool {
    steps != Some(false) || range.max.saturating_sub(range.min) <= UNIT
}

#[cfg(test)]
mod tests;
