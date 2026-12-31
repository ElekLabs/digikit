//! What a choice is, told from the declaration of a parameter alone.
use dkrt_sdk::rows::{ROW_ONOFF, ROW_PLAY, ROW_SLOT};
use dkrt_svc_bitmap::glyph::KIND_STATES;

/// Is a parameter a choice? `row` is the row template its knob follows (`DK_ROW_*`), `offered` its `DK_OFFERED` options (0: none), `glyph` the kind of its glyph
/// (0: no glyph). A list (on/off, play mode, offered options, a glyph with one picture for each state) and a picker (a sample slot) are choices. A number is none,
/// whatever its glyph draws.
pub fn is_choice(row: u32, offered: u32, glyph: u8) -> bool {
    offered != 0 || [ROW_ONOFF, ROW_PLAY, ROW_SLOT].contains(&row) || glyph == KIND_STATES
}

#[cfg(test)]
mod tests;
