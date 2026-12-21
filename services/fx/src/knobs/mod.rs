//! The knobs of the effect pages: the values in the kit's array against the DSP rows, the parameter rows, the glyphs.
mod kit_values;
mod knob_glyphs;
mod knobs;
mod lease;
mod seed;
#[cfg(test)]
mod tests;
mod tick;
pub(crate) use kit_values::*;
pub use knob_glyphs::glyph_entry;
pub use knobs::Knobs;
