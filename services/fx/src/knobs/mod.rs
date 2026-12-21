//! The knobs of the effect pages: the values in the kit's array against the DSP rows, the parameter rows, the glyphs.
mod kit_values;
pub(crate) mod knob_glyphs;
mod knob_row;
mod knobs;
#[cfg(test)]
mod tests;
pub(crate) use kit_values::*;
pub use knob_glyphs::glyph_entry;
pub(crate) use knob_row::*;
pub use knobs::*;
