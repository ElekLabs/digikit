//! What a choice is, told from the declaration of a parameter alone. The machines service brings a choice whole to the voice, and the packer warns about a narrow number.
use crate::rows::{ROW_ONOFF, ROW_PLAY, ROW_SLOT};

/// The byte of a `dk_glyph` (`sdk/include/dk/design/glyph.h`) that holds its kind.
pub const GLYPH_OFF_KIND: usize = 2;
/// The kind of a glyph with one picture for each state (`DK_GLYPH_KIND_STATES`).
pub const GLYPH_KIND_STATES: u8 = 2;

/// A number with at most this many values reads as a list of modes.
const NARROW_STEPS: i32 = 16;

/// Is a parameter a choice? `row` is the row template its knob follows (`DK_ROW_*`), `offered` its `DK_OFFERED` options (0: none), `glyph` the kind of its glyph
/// (0: no glyph). A list (on/off, play mode, offered options, a glyph with one picture for each state) and a picker (a sample slot) are choices. A number is none,
/// whatever its glyph draws.
pub fn is_choice(row: u32, offered: u32, glyph: u8) -> bool {
    offered != 0 || [ROW_ONOFF, ROW_PLAY, ROW_SLOT].contains(&row) || glyph == GLYPH_KIND_STATES
}

/// How many values a number from `min` to `max` (in 1/256 units) has, when they are few enough that they can be modes: the firmware smooths it, so a change plays the values
/// between two of them. None for a choice (`is_choice`) and for a wide number.
pub fn narrow_number(min: i32, max: i32, row: u32, offered: u32, glyph: u8) -> Option<i32> {
    let steps = (max - min) / 256 + 1;
    (steps <= NARROW_STEPS && !is_choice(row, offered, glyph)).then_some(steps)
}

#[cfg(test)]
mod tests;
