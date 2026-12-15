//! `dk_glyph` (sdk/include/dk/design/glyph.h) records built from the glyph set, leaked for the run: a story asks for one by id.
use crate::glyph_set::GlyphSet;
use std::collections::HashMap;
use std::ffi::c_char;

/// The C struct, field for field (see the header: `w`, `h`, `kind`, `range`, three counts and a reserved word, then the three pointers).
#[repr(C)]
pub struct CGlyph {
    w: u8,
    h: u8,
    kind: u8,
    range: u8,
    pub frame_count: u16,
    value_count: u16,
    state_count: u16,
    reserved: u16,
    pub frames: *const u32,
    value_map: *const u16,
    state_names: *const *const c_char,
}
// the records are written once and only read afterwards
unsafe impl Sync for CGlyph {}
unsafe impl Send for CGlyph {}

impl CGlyph {
    /// Frame `frame` (the last one for a larger number) as columns and the height; the `glyph` call of the canvas.
    pub fn draw(&self, frame: u32, f: impl FnOnce(&[u32], u32)) {
        if self.frame_count == 0 || self.frames.is_null() {
            return;
        }
        let frame = frame.min(self.frame_count as u32 - 1) as usize;
        // SAFETY: `frame_count * w` columns, as built by `CGlyphs`
        let columns = unsafe {
            std::slice::from_raw_parts(self.frames.add(frame * self.w as usize), self.w as usize)
        };
        f(columns, self.h as u32);
    }
}

pub struct CGlyphs(HashMap<String, &'static CGlyph>);

impl CGlyphs {
    pub fn all(set: &GlyphSet) -> Self {
        let mut map = HashMap::new();
        for (id, g) in set.iter() {
            let frames: Vec<u32> = g.frames.iter().flatten().copied().collect();
            let frames: &'static [u32] = Box::leak(frames.into_boxed_slice());
            let value_map: &'static [u16] = Box::leak(g.value_map.clone().into_boxed_slice());
            let record = CGlyph {
                w: g.w as u8,
                h: g.h as u8,
                kind: g.kind,
                range: g.range,
                frame_count: g.frames.len() as u16,
                value_count: value_map.len() as u16,
                state_count: 0,
                reserved: 0,
                frames: frames.as_ptr(),
                value_map: if value_map.is_empty() {
                    std::ptr::null()
                } else {
                    value_map.as_ptr()
                },
                state_names: std::ptr::null(),
            };
            map.insert(id.clone(), &*Box::leak(Box::new(record)));
        }
        CGlyphs(map)
    }
    /// Every glyph with its id, sorted by id.
    pub fn sorted(&self) -> Vec<(&String, &'static CGlyph)> {
        let mut all: Vec<_> = self.0.iter().map(|(id, g)| (id, *g)).collect();
        all.sort_by(|a, b| a.0.cmp(b.0));
        all
    }
    pub fn get(&self, id: &str) -> *const CGlyph {
        self.0
            .get(id)
            .map_or(std::ptr::null(), |g| *g as *const CGlyph)
    }
}
