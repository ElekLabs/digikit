//! Parameter glyphs: a module's `dk_glyph` drawn in place of the stock knob of a parameter cell (docs/design/design-system.md section 5, finding 189).
//!
//! The firmware's one cell paint calls the parameter set's knob drawing once per cell with `(code, value, bitmap, x, y)`; the service's hook there (`dks/src/glyph.rs`) asks
//! `draw` whether the parameter code has a glyph and, if so, blits one frame of it and skips the stock knob; text and highlight stay stock. A parameter has a glyph from
//! `dk_machine_param_set_glyph` (machine parameters, through the commit and `apply`) or from the fx service (`dk_machine_glyph_set`, its parameter codes); the table is the owner's
//! and a module's entries go when its parameter rows are given back.
//! Layout: `shape` (a `dk_glyph` as the service reads it and the frame a value picks), `table` (`GlyphTable`: the entry of each parameter code), `paint` (`draw`: the frame a value picks and the blit over the `Stock` trait).
mod paint;
mod shape;
mod table;

pub use paint::{draw, Blit, Stock};
pub use shape::{Shape, KIND_STATES, KIND_STATIC, KIND_VALUE, MAX_WIDTH};
pub use table::{Entry, GlyphTable, GLYPHS};
