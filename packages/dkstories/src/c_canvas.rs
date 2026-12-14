//! `dk_canvas` (sdk/include/dk/platform/canvas.h) over the machines page canvas: each call of the C table calls the `Canvas` the page logic handed to the draw callback.
//! The canvas lives for the draw callback only; the table reaches it through a thread-local pointer set around the story.
use crate::c_glyph::CGlyph;
use crate::surface::HostSurface;
use dkrt_svc_machines::native_page::Canvas;
use std::cell::Cell;
use std::ffi::{c_char, CStr};

type Active = Canvas<'static, HostSurface<'static>>;

thread_local! {
    static ACTIVE: Cell<*mut Active> = const { Cell::new(std::ptr::null_mut()) };
}

/// The C struct, in the order of the header.
#[repr(C)]
pub struct CCanvas {
    width: u32,
    height: u32,
    text: extern "C" fn(i32, i32, *const c_char),
    fill_rect: extern "C" fn(i32, i32, i32, i32, i32),
    invert_rect: extern "C" fn(i32, i32, i32, i32),
    frame_rect: extern "C" fn(i32, i32, i32, i32, i32),
    text_width: extern "C" fn(*const c_char) -> i32,
    text_in: extern "C" fn(i32, i32, u32, *const c_char),
    text_width_in: extern "C" fn(u32, *const c_char) -> i32,
    blit: extern "C" fn(*const u32, u32, u32, i32, i32),
    glyph: extern "C" fn(*const CGlyph, u32, i32, i32),
}

fn with<R: Default>(f: impl FnOnce(&mut Active) -> R) -> R {
    let p = ACTIVE.with(|a| a.get());
    // SAFETY: set by `run` around the story, which calls only while the canvas is alive
    unsafe { p.as_mut() }.map_or_else(R::default, f)
}

fn bytes<'a>(text: *const c_char) -> &'a [u8] {
    if text.is_null() {
        &[]
    } else {
        // SAFETY: the story passes a NUL-terminated string
        unsafe { CStr::from_ptr(text) }.to_bytes()
    }
}

extern "C" fn text(x: i32, y: i32, t: *const c_char) {
    with(|c| c.text(x, y, bytes(t)));
}
extern "C" fn fill_rect(x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    with(|c| c.fill_rect(x0, y0, x1, y1, color));
}
extern "C" fn invert_rect(x0: i32, y0: i32, x1: i32, y1: i32) {
    with(|c| c.invert_rect(x0, y0, x1, y1));
}
extern "C" fn frame_rect(x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    with(|c| c.frame_rect(x0, y0, x1, y1, color));
}
extern "C" fn text_width(t: *const c_char) -> i32 {
    if t.is_null() {
        return 0;
    }
    with(|c| c.text_width_in(0, bytes(t)))
}
extern "C" fn text_in(x: i32, y: i32, font: u32, t: *const c_char) {
    with(|c| c.text_in(x, y, font, bytes(t)));
}
extern "C" fn text_width_in(font: u32, t: *const c_char) -> i32 {
    if t.is_null() {
        return 0;
    }
    with(|c| c.text_width_in(font, bytes(t)))
}
extern "C" fn blit(columns: *const u32, w: u32, h: u32, x: i32, y: i32) {
    if columns.is_null() {
        return;
    }
    // SAFETY: `w` columns at `columns`, as the header says
    let columns = unsafe { std::slice::from_raw_parts(columns, w as usize) };
    with(|c| c.blit(columns, h, x, y));
}
extern "C" fn glyph(g: *const CGlyph, frame: u32, x: i32, y: i32) {
    // SAFETY: a record of `CGlyphs`
    let Some(g) = (unsafe { g.as_ref() }) else { return };
    g.draw(frame, |columns, h| with(|c| c.blit(columns, h, x, y)));
}

/// Runs `story` on `canvas`: `story` is given the C table.
pub fn run<S>(canvas: &mut Canvas<'_, HostSurface<'_>>, story: impl FnOnce(*const CCanvas) -> S) -> S {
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
    };
    // SAFETY: the lifetimes are erased for the thread-local; the pointer is cleared before `canvas` can end
    let p = (canvas as *mut Canvas<'_, HostSurface<'_>>).cast::<Active>();
    ACTIVE.with(|a| a.set(p));
    let out = story(&table);
    ACTIVE.with(|a| a.set(std::ptr::null_mut()));
    out
}
