//! The C driver of the canvas contract (sdk/tests/canvas/sub_driver.c) for the conformance test of a `dk_canvas` provider written in Rust: the calls of every case, drawn on
//! the current canvas, which is the provider's root `dk_canvas` or the innermost box of `dk_canvas_sub` (<dk/platform/sub_canvas.h>) made from it. `sd_begin` takes the root
//! (a `const dk_canvas *`) and resets the boxes.
use std::ffi::{c_char, c_int};

extern "C" {
    pub fn sd_begin(root: *const u8);
    pub fn sd_sub(x: c_int, y: c_int, w: c_int, h: c_int);
    pub fn sd_end_sub();
    pub fn sd_fill(x0: c_int, y0: c_int, x1: c_int, y1: c_int, color: c_int);
    pub fn sd_invert(x0: c_int, y0: c_int, x1: c_int, y1: c_int);
    pub fn sd_frame(x0: c_int, y0: c_int, x1: c_int, y1: c_int, color: c_int);
    pub fn sd_text(x: c_int, y: c_int, s: *const c_char);
    pub fn sd_text_in(x: c_int, y: c_int, font: c_int, s: *const c_char);
    pub fn sd_text_width_in(font: c_int, s: *const c_char) -> c_int;
    pub fn sd_text_height_in(font: c_int) -> c_int;
    pub fn sd_blit(columns: *const u32, w: u32, h: u32, x: c_int, y: c_int);
    pub fn sd_glyph(
        w: u32,
        h: u32,
        frames: u32,
        frame: u32,
        x: c_int,
        y: c_int,
        columns: *const u32,
    );
}
