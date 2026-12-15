//! `dk_canvas` (sdk/include/dk/platform/canvas.h) over the machines page canvas: each call of the C table calls the `Canvas` the page logic handed to the draw callback.
//! The table embeds the `dk_canvas` header as its first member and holds the canvas it draws on after it, so a call finds it through `self` and nothing is kept in a static.
//! The machines `CCanvas` has the same shape; its `glyph` reads a module's image at a 32-bit address, which the host has none of, so the stories keep their own `glyph`.
use crate::c_glyph::CGlyph;
use crate::surface::HostSurface;
use dkrt_svc_machines::native_page::Canvas;
use std::cell::Cell;
use std::ffi::{c_char, CStr};

type Active = Canvas<'static, HostSurface<'static>>;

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
    canvas: *mut Active,
    /// Pixels the story drew outside the canvas (what the canvas cut at its edge): see `outside_rect`.
    clipped: Cell<u64>,
}

fn with<R: Default>(me: *const CCanvas, f: impl FnOnce(&mut Active) -> R) -> R {
    // SAFETY: `me` is the table `run` built, alive around the story, and `canvas` outlives it
    let canvas = unsafe { me.as_ref() }.and_then(|m| unsafe { m.canvas.as_mut() });
    canvas.map_or_else(R::default, f)
}
/// The pixels of the rectangle with corners (x0, y0) and (x1, y1) that lie outside a `w` x `h` canvas.
fn outside_rect(w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32) -> u64 {
    let (x0, x1) = (x0.min(x1) as i64, x0.max(x1) as i64);
    let (y0, y1) = (y0.min(y1) as i64, y0.max(y1) as i64);
    let area = (x1 - x0 + 1) * (y1 - y0 + 1);
    let inside_w = (x1.min(w as i64 - 1) - x0.max(0) + 1).max(0);
    let inside_h = (y1.min(h as i64 - 1) - y0.max(0) + 1).max(0);
    (area - inside_w * inside_h) as u64
}
/// Counts `n` pixels as clipped.
fn clip(me: *const CCanvas, n: u64) {
    // SAFETY: `me` is the table `run` built
    if let Some(m) = unsafe { me.as_ref() } {
        m.clipped.set(m.clipped.get().saturating_add(n));
    }
}
fn clip_rect(me: *const CCanvas, x0: i32, y0: i32, x1: i32, y1: i32) {
    // SAFETY: as in `clip`
    if let Some(m) = unsafe { me.as_ref() } {
        clip(me, outside_rect(m.width, m.height, x0, y0, x1, y1));
    }
}
/// Lit pixels of `columns` (bit 31 the top row) drawn at (x, y) that fall outside the canvas.
fn clip_columns(me: *const CCanvas, columns: &[u32], h: u32, x: i32, y: i32) {
    // SAFETY: as in `clip`
    let Some(m) = (unsafe { me.as_ref() }) else {
        return;
    };
    let mut n = 0;
    for (i, &column) in columns.iter().enumerate() {
        for r in 0..h.min(32) {
            let (px, py) = (x as i64 + i as i64, y as i64 + r as i64);
            let outside = px < 0 || py < 0 || px >= m.width as i64 || py >= m.height as i64;
            if outside && column >> (31 - r) & 1 != 0 {
                n += 1;
            }
        }
    }
    clip(me, n);
}
/// The text box (the measured width, the font's height) at (x, y), outside the canvas.
fn clip_text(me: *const CCanvas, x: i32, y: i32, font: u32, t: &[u8]) {
    let (w, h) = with(me, |c| (c.text_width_in(font, t), c.text_height_in(font)));
    if w > 0 && h > 0 {
        clip_rect(me, x, y, x + w - 1, y + h - 1);
    }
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
    clip_text(me, x, y, 0, bytes(t));
    with(me, |c| c.text(x, y, bytes(t)));
}
extern "C" fn fill_rect(me: *const CCanvas, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    clip_rect(me, x0, y0, x1, y1);
    with(me, |c| c.fill_rect(x0, y0, x1, y1, color));
}
extern "C" fn invert_rect(me: *const CCanvas, x0: i32, y0: i32, x1: i32, y1: i32) {
    clip_rect(me, x0, y0, x1, y1);
    with(me, |c| c.invert_rect(x0, y0, x1, y1));
}
extern "C" fn frame_rect(me: *const CCanvas, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    // the four edges, each a line of one pixel
    clip_rect(me, x0, y0, x1, y0);
    clip_rect(me, x0, y1, x1, y1);
    clip_rect(me, x0, y0, x0, y1);
    clip_rect(me, x1, y0, x1, y1);
    with(me, |c| c.frame_rect(x0, y0, x1, y1, color));
}
extern "C" fn text_width(me: *const CCanvas, t: *const c_char) -> i32 {
    if t.is_null() {
        return 0;
    }
    with(me, |c| c.text_width_in(0, bytes(t)))
}
extern "C" fn text_in(me: *const CCanvas, x: i32, y: i32, font: u32, t: *const c_char) {
    clip_text(me, x, y, font, bytes(t));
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
    clip_columns(me, columns, h, x, y);
    with(me, |c| c.blit(columns, h, x, y));
}
extern "C" fn glyph(me: *const CCanvas, g: *const CGlyph, frame: u32, x: i32, y: i32) {
    // SAFETY: a record of `CGlyphs`
    let Some(g) = (unsafe { g.as_ref() }) else {
        return;
    };
    g.draw(frame, |columns, h| {
        clip_columns(me, columns, h, x, y);
        with(me, |c| c.blit(columns, h, x, y))
    });
}

extern "C" fn text_height_in(me: *const CCanvas, font: u32) -> i32 {
    with(me, |c| c.text_height_in(font))
}

/// Runs `story` on `canvas`: `story` is given the C table. Returns what `story` returns and the pixels it drew outside the canvas.
pub fn run<S>(
    canvas: &mut Canvas<'_, HostSurface<'_>>,
    story: impl FnOnce(*const CCanvas) -> S,
) -> (S, u64) {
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
        // SAFETY: the lifetimes are erased; the table is dropped before `canvas` can end
        canvas: (canvas as *mut Canvas<'_, HostSurface<'_>>).cast::<Active>(),
        clipped: Cell::new(0),
    };
    let result = story(&table);
    (result, table.clipped.get())
}
