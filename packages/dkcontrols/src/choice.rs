//! What a choice is, told from the declaration of a parameter alone. The machines service brings a choice whole to the voice, and the packer warns about a narrow number.
use dkrt_sdk::rows::{ROW_ONOFF, ROW_PLAY, ROW_SLOT};

/// Is a parameter a choice? `role` is the row template its knob follows (`DK_ROW_*`), `offered` its `DK_OFFERED` options (0: none), `states_glyph` whether its glyph
/// has one picture for each state. A list (on/off, play mode, offered options, such a glyph) and a picker (a sample slot) are choices. A number is none, whatever its
/// glyph draws.
pub fn is_choice(role: u32, offered: u32, states_glyph: bool) -> bool {
    offered != 0 || [ROW_ONOFF, ROW_PLAY, ROW_SLOT].contains(&role) || states_glyph
}

#[cfg(test)]
mod tests;

/// A number with at most this many values reads as a list of modes.
const NARROW_STEPS: i32 = 16;

/// How many values a number from `min` to `max` (in 1/256 units) has, when they are few enough that they can be modes: the firmware smooths it, so a change plays the values
/// between two of them. None for a choice (`is_choice`) and for a wide number.
pub fn narrow_number(
    min: i32,
    max: i32,
    role: u32,
    offered: u32,
    states_glyph: bool,
) -> Option<i32> {
    let steps = (max - min) / 256 + 1;
    (steps <= NARROW_STEPS && !is_choice(role, offered, states_glyph)).then_some(steps)
}
