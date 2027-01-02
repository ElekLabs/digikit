//! Parameter glyphs: a module's `dk_glyph` drawn in place of the stock knob of a parameter cell (docs/design/design-system.md section 5, finding 189).
//!
//! The firmware's cell paint calls the knob drawing of the cell's `ParameterSet` class once per cell with `(code, value, bitmap, x, y)`. A service that draws glyphs takes the
//! vtable word of its class (`machines` the Sound class, `fx` the Fx class) and its method asks its own table for the code; `knob` blits one frame of the glyph and
//! makes the stock call for every other code. Text and highlight stay stock. This is the one implementation both services call; each keeps its own table.
//! Layout (`dkrt-svc-bitmap`, with the firmware tile objects of the lfo service: both are what a service shares to put its own picture into a firmware cell): `shape` (a `dk_glyph` as it is read and the frame a value picks), `table` (`GlyphTable`: the entry of each parameter code), `paint` (`draw`: the geometry and the blit over the `Stock` trait),
//! `knob` (the firmware side: a frame as a one-band `Bitmap` blitted onto the cell's bitmap).
mod knob;
mod paint;
mod shape;
mod table;

pub use knob::{knob, BitmapStock, BlitFn, KnobCall, StockKnobFn};
pub use paint::{blit_rows, draw, Blit, Cover, Stock};
pub use shape::{Shape, KIND_STATES, KIND_STATIC, KIND_VALUE, MAX_WIDTH, OFF_KIND};
pub use table::{Entry, GlyphTable};
