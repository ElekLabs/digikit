//! The glyph data of a module build: `dk_glyphs.h` and `dk_glyphs.c`, made from the pixel JSON that packages/dkglyph renders (the default
//! glyph set with the module's own `glyphs/` folder laid over it; docs/design/design-system.md). `GlyphSet` is the parsed JSON, `pack` turns
//! one frame into the firmware's column words, `generate` writes the two C files and their digest. The native build gets the JSON from
//! `node` (`dkglyph`); the browser passes JSON rendered in its worker. A module that names no glyph gets neither file.

mod bitmap;
mod c_files;
mod dkglyph;
mod generated;
mod json;
mod uses;

pub use c_files::is_frames_section;
pub use dkglyph::read_json;
pub use generated::{Generated, HEADER, SOURCE, generate};
pub use uses::{Uses, uses_of, uses_of_files};
