//! `dk_canvas` (sdk/include/dk/platform/canvas.h) over the machines page canvas: each call of the C table calls the `Canvas` the page logic handed to the draw callback.
//! The table embeds the `dk_canvas` header as its first member and holds the canvas it draws on after it, so a call finds it through `self` and nothing is kept in a static.
//! The machines `CCanvas` has the same shape; its `glyph` reads a module's image at a 32-bit address, which the host has none of, so the stories keep their own `glyph`.
//! This is the third provider of the `dk_canvas` contract (sdk/tests/canvas/canvas.contract.test.txt): `conformance.rs` runs its cases through this table.
use crate::c_glyph::CGlyph;
use dkrt_svc_machines::native_page::{Canvas, Surface};
use std::ffi::{c_char, CStr};

/// What the C table draws on: a canvas that has the calls of the header, the machines page canvas (a page story) or the whole screen (the same canvas over a screen-sized surface, a screen story).
pub trait Target {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32);
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32);
    fn frame_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32);
    fn text_in(&mut self, x: i32, y: i32, font: u32, text: &[u8]);
    fn text_width_in(&mut self, font: u32, text: &[u8]) -> i32;
    fn blit(&mut self, columns: &[u32], height: u32, x: i32, y: i32);
    fn text_height_in(&mut self, font: u32) -> i32;
}

impl<S: Surface> Target for Canvas<'_, S> {
    fn width(&self) -> u32 {
        Canvas::width(self)
    }
    fn height(&self) -> u32 {
        Canvas::height(self)
    }
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        Canvas::fill_rect(self, x0, y0, x1, y1, color)
    }
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        Canvas::invert_rect(self, x0, y0, x1, y1)
    }
    fn frame_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        Canvas::frame_rect(self, x0, y0, x1, y1, color)
    }
    fn text_in(&mut self, x: i32, y: i32, font: u32, text: &[u8]) {
        Canvas::text_in(self, x, y, font, text)
    }
    fn text_width_in(&mut self, font: u32, text: &[u8]) -> i32 {
        Canvas::text_width_in(self, font, text)
    }
    fn blit(&mut self, columns: &[u32], height: u32, x: i32, y: i32) {
        Canvas::blit(self, columns, height, x, y)
    }
    fn text_height_in(&mut self, font: u32) -> i32 {
        Canvas::text_height_in(self, font)
    }
}

/// The C struct, in the order of the header, followed by the canvas it draws on.
#[repr(C)]
pub struct CCanvas {
    width: u32,
    height: u32,
    text: extern "C" fn(*const CCanvas, i32, i32, *const c_char),
    fill_rect: extern "C" fn(*const CCanvas, i32, i32, i32, i32, i32),
    invert_rect: extern "C" fn(*const CCanvas, i32, i32, i32, i32),
    frame_rect: extern "C" fn(*const CCanvas, i32, i32, i32, i32, i32),
    text_width: extern "C" fn(*const CCanvas, *const c_char) -> i32,
    text_in: extern "C" fn(*const CCanvas, i32, i32, u32, *const c_char),
    text_width_in: extern "C" fn(*const CCanvas, u32, *const c_char) -> i32,
    blit: extern "C" fn(*const CCanvas, *const u32, u32, u32, i32, i32),
    glyph: extern "C" fn(*const CCanvas, *const CGlyph, u32, i32, i32),
    text_height_in: extern "C" fn(*const CCanvas, u32) -> i32,
    canvas: *mut (dyn Target + 'static),
}

fn with<R: Default>(me: *const CCanvas, f: impl FnOnce(&mut dyn Target) -> R) -> R {
    // SAFETY: `me` is the table `run` built, alive around the story, and `canvas` outlives it
    let canvas = unsafe { me.as_ref() }.and_then(|m| unsafe { m.canvas.as_mut() });
    canvas.map_or_else(R::default, f)
}
fn bytes<'a>(text: *const c_char) -> &'a [u8] {
    if text.is_null() {
        &[]
    } else {
        // SAFETY: the story passes a NUL-terminated string
        unsafe { CStr::from_ptr(text) }.to_bytes()
    }
}

extern "C" fn text(me: *const CCanvas, x: i32, y: i32, t: *const c_char) {
    with(me, |c| c.text_in(x, y, 0, bytes(t)));
}
extern "C" fn fill_rect(me: *const CCanvas, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    with(me, |c| c.fill_rect(x0, y0, x1, y1, color));
}
extern "C" fn invert_rect(me: *const CCanvas, x0: i32, y0: i32, x1: i32, y1: i32) {
    with(me, |c| c.invert_rect(x0, y0, x1, y1));
}
extern "C" fn frame_rect(me: *const CCanvas, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    with(me, |c| c.frame_rect(x0, y0, x1, y1, color));
}
extern "C" fn text_width(me: *const CCanvas, t: *const c_char) -> i32 {
    if t.is_null() {
        return 0;
    }
    with(me, |c| c.text_width_in(0, bytes(t)))
}
extern "C" fn text_in(me: *const CCanvas, x: i32, y: i32, font: u32, t: *const c_char) {
    with(me, |c| c.text_in(x, y, font, bytes(t)));
}
extern "C" fn text_width_in(me: *const CCanvas, font: u32, t: *const c_char) -> i32 {
    if t.is_null() {
        return 0;
    }
    with(me, |c| c.text_width_in(font, bytes(t)))
}
extern "C" fn blit(me: *const CCanvas, columns: *const u32, w: u32, h: u32, x: i32, y: i32) {
    if columns.is_null() {
        return;
    }
    // SAFETY: `w` columns at `columns`, as the header says
    let columns = unsafe { std::slice::from_raw_parts(columns, w as usize) };
    with(me, |c| c.blit(columns, h, x, y));
}
extern "C" fn glyph(me: *const CCanvas, g: *const CGlyph, frame: u32, x: i32, y: i32) {
    // SAFETY: a record of `CGlyphs`
    let Some(g) = (unsafe { g.as_ref() }) else {
        return;
    };
    g.draw(frame, |columns, h| with(me, |c| c.blit(columns, h, x, y)));
}

extern "C" fn text_height_in(me: *const CCanvas, font: u32) -> i32 {
    with(me, |c| c.text_height_in(font))
}

/// A `dk_clip_count` of sdk/include/dk/platform/sub_canvas.h.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CClipCount {
    pixels: u32,
    chars: u32,
}

impl CClipCount {
    /// Everything the story did not draw: lit pixels and characters.
    pub fn clipped(self) -> u64 {
        u64::from(self.pixels) + u64::from(self.chars)
    }

    /// The characters left out of its texts, by a box or by a component.
    pub fn text(self) -> u64 {
        u64::from(self.chars)
    }
}

/// Runs `story` on `canvas`: `story` is given the C table (as the page) and a record to count into, and draws in a counted box (sdk/stories/run.c, host/contexts.c). Returns what the
/// boxes cut off (the lit pixels and the characters they did not draw) and what its components left out of a text.
pub fn run(
    canvas: &mut dyn Target,
    story: impl FnOnce(*const std::ffi::c_void, *mut CClipCount),
) -> CClipCount {
    let table = CCanvas {
        width: canvas.width(),
        height: canvas.height(),
        text,
        fill_rect,
        invert_rect,
        frame_rect,
        text_width,
        text_in,
        text_width_in,
        blit,
        glyph,
        text_height_in,
        // SAFETY: the lifetime is erased; the table is dropped before `canvas` can end
        canvas: unsafe {
            std::mem::transmute::<&mut dyn Target, *mut (dyn Target + 'static)>(canvas)
        },
    };
    let mut cut = CClipCount::default();
    story((&table as *const CCanvas).cast(), &mut cut);
    cut
}

#[cfg(test)]
mod conformance;
