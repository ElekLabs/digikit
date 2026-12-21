//! The glyphs of the effect knobs (docs/design/design-system.md section 5): the table of the parameter codes of this service's own knobs, which the knob method of the Fx class (`dks/src/glyph.rs`) reads.
//! `apply` registers the glyphs a page's knobs have, `remove` takes them back with the page, so no entry outlives the image of the module that gave it.
use crate::image::*;
use dkrt_svc_bitmap::glyph::Entry;

/// Give the knobs `0..n` of the page whose first parameter code is `first` the glyphs in `glyphs` (knob `j` is code `first + j`; 0: stock), over the raw range 0 to `raw_max` of the kit's array.
pub(crate) fn register(first: u32, glyphs: &[u32], n: usize, raw_max: i32) {
    let table = &mut fs().glyphs;
    for (j, &g) in glyphs.iter().take(n).enumerate() {
        if g != 0 {
            table.set(first + j as u32, g, 0, raw_max);
        }
    }
}

/// Take back the glyphs of the `words` codes from `first` (a page's knobs and its MIX).
pub(crate) fn forget(first: u32, words: usize) {
    let table = &mut fs().glyphs;
    for j in 0..words {
        table.set(first + j as u32, 0, 0, 0);
    }
}

/// The glyph of parameter `code`, if it is a knob of a loaded effect that has one.
pub fn glyph_entry(code: u32) -> Option<Entry> {
    fs().glyphs.find(code)
}
