//! The glyphs of the effect knobs (docs/design/design-system.md section 5): the table of the parameter codes of this service's own knobs, which the knob method of the Fx class (`dks/src/glyph.rs`) reads.
//! `apply` registers the glyphs a page's knobs have, `remove` takes them back with the page, so no entry outlives the image of the module that gave it.
use crate::image::*;
use core::ptr::addr_of_mut;
use dkrt_abi::dsp::MAX_FX;
use dkrt_svc_bitmap::glyph::{Entry, GlyphTable};

/// The glyph of each knob of a loaded effect, by parameter code. `dks_knob` (the firmware calls it) reads it with no owner in hand, so the table is a static; only `KnobGlyphs` writes it.
/// All-zero bytes are an empty table.
static mut GLYPHS: GlyphTable<{ MAX_FX * KNOBS }> = unsafe { core::mem::zeroed() };

fn table() -> &'static mut GlyphTable<{ MAX_FX * KNOBS }> {
    // SAFETY: the UI task is the one writer, and the knob method reads on the same task
    unsafe { &mut *addr_of_mut!(GLYPHS) }
}

/// The owner of the glyph table: the one writer, `Knobs` has it as a field. It holds no state of its own.
#[derive(Default)]
pub(crate) struct KnobGlyphs;

impl KnobGlyphs {
    /// Give the knobs `0..n` of the page whose first parameter code is `first` the glyphs in `glyphs` (knob `j` is code `first + j`; 0: stock), over the raw range 0 to `raw_max` of the kit's array.
    pub(crate) fn register(&self, first: u32, glyphs: &[u32], n: usize, raw_max: i32) {
        let table = table();
        for (j, &g) in glyphs.iter().take(n).enumerate() {
            if g != 0 {
                table.set(first + j as u32, g, 0, raw_max);
            }
        }
    }

    /// Take back the glyphs of the `words` codes from `first` (a page's knobs and its MIX).
    pub(crate) fn forget(&self, first: u32, words: usize) {
        let table = table();
        for j in 0..words {
            table.set(first + j as u32, 0, 0, 0);
        }
    }
}

/// The glyph of parameter `code`, if it is a knob of a loaded effect that has one.
pub fn glyph_entry(code: u32) -> Option<Entry> {
    table().find(code)
}
