//! The C face of a page [`Canvas`]: the `dk_canvas` a module's draw callback is handed (sdk/include/dk/platform/canvas.h). Its layout is the header's (the width and the height, then the
//! ten calls, each an address) followed by the provider's own state, the pointer to the [`Canvas`] it draws on, so the first argument of every call (`self`, the `dk_canvas`
//! pointer the module passes) leads to that canvas and nothing is kept in a static. Every address is a `usize`, which is 4 bytes on the ColdFire (the layout the module's C
//! struct has, asserted below and by the fixture) and the pointer width of the host (the layout of the C struct on the host, which the conformance test builds the cases through).
use super::canvas::Canvas;
#[cfg(target_pointer_width = "32")]
use super::canvas_bytes::CANVAS_BYTES;
use super::canvas_bytes::{CANVAS_CALLS, OFF_CANVAS_CALLS, OFF_CANVAS_HEIGHT, OFF_CANVAS_WIDTH};
use super::surface::Surface;
use core::ffi::c_void;
use core::marker::PhantomData;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_bitmap::glyph::Shape;

/// The `dk_canvas` of a draw callback, with the canvas behind it. Valid for the one callback; `Canvas` is borrowed for as long.
#[repr(C)]
pub struct CCanvas<S> {
    width: u32,
    height: u32,
    calls: [usize; CANVAS_CALLS],
    canvas: *mut c_void,
    /// [`MAGIC`] while this is the canvas `new` made: a call refuses a `self` that is not (a copy of the 48-byte `dk_canvas` header has no state after it).
    magic: u32,
    surface: PhantomData<fn(&mut S)>,
}

/// The tag `new` stamps behind the canvas pointer and every call checks before it follows the pointer.
const MAGIC: u32 = 0x44_4B_43_56;

// the header's fields are where the module's struct has them, and on the ColdFire the state follows its `CANVAS_BYTES`
const _: () = assert!(core::mem::offset_of!(CCanvas<()>, width) == OFF_CANVAS_WIDTH);
const _: () = assert!(core::mem::offset_of!(CCanvas<()>, height) == OFF_CANVAS_HEIGHT);
const _: () = assert!(core::mem::offset_of!(CCanvas<()>, calls) == OFF_CANVAS_CALLS);
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::offset_of!(CCanvas<()>, canvas) == CANVAS_BYTES);

impl<S: Surface> CCanvas<S> {
    /// The C canvas over `canvas`, whose calls are the ten below.
    pub fn new(canvas: &mut Canvas<'_, S>) -> Self {
        CCanvas {
            width: canvas.width(),
            height: canvas.height(),
            calls: [
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                text::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                fill::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                invert::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                frame::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                text_width::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                text_in::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                text_width_in::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                blit::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                glyph::<S> as *const () as usize,
                // ast-grep-ignore: no-raw-device-address -- a call word of the dk_canvas C struct: a function address as usize (the pointer width), no device address
                text_height_in::<S> as *const () as usize,
            ],
            canvas: canvas as *mut Canvas<'_, S> as *mut c_void,
            magic: MAGIC,
            surface: PhantomData,
        }
    }
    /// The `const dk_canvas *` to pass to the module.
    pub fn as_ptr(&self) -> *const u8 {
        self as *const Self as *const u8
    }
}

/// The canvas behind `me`, or none for a null `self` or one without the tag (a copied `dk_canvas`: best effort, it reads the words after the copy, which
/// the header forbids; a box's `self` is its own `dk_canvas` and never reaches here, its calls go to the parent's `self`).
unsafe fn canvas_of<'a, S: Surface + 'a>(me: *const CCanvas<S>) -> Option<&'a mut Canvas<'a, S>> {
    if me.is_null() || (*me).magic != MAGIC {
        return None;
    }
    ((*me).canvas as *mut Canvas<'a, S>).as_mut()
}

/// The text of a call: up to 32 bytes before the NUL (the canvas bounds it again).
unsafe fn c_text<'a>(text: *const u8) -> Option<&'a [u8]> {
    if text.is_null() {
        return None;
    }
    let mut n = 0;
    while n < 32 && *text.add(n) != 0 {
        n += 1;
    }
    Some(core::slice::from_raw_parts(text, n))
}

unsafe extern "C" fn text<S: Surface>(me: *const CCanvas<S>, x: i32, y: i32, text: *const u8) {
    if let (Some(canvas), Some(text)) = (canvas_of(me), c_text(text)) {
        canvas.text(x, y, text);
    }
}
unsafe extern "C" fn fill<S: Surface>(
    me: *const CCanvas<S>,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: i32,
) {
    if let Some(canvas) = canvas_of(me) {
        canvas.fill_rect(x0, y0, x1, y1, color);
    }
}
unsafe extern "C" fn invert<S: Surface>(me: *const CCanvas<S>, x0: i32, y0: i32, x1: i32, y1: i32) {
    if let Some(canvas) = canvas_of(me) {
        canvas.invert_rect(x0, y0, x1, y1);
    }
}
unsafe extern "C" fn frame<S: Surface>(
    me: *const CCanvas<S>,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: i32,
) {
    if let Some(canvas) = canvas_of(me) {
        canvas.frame_rect(x0, y0, x1, y1, color);
    }
}
unsafe extern "C" fn text_width<S: Surface>(me: *const CCanvas<S>, text: *const u8) -> i32 {
    match (canvas_of(me), c_text(text)) {
        (Some(canvas), Some(text)) => canvas.text_width_in(0, text),
        _ => 0,
    }
}
unsafe extern "C" fn text_in<S: Surface>(
    me: *const CCanvas<S>,
    x: i32,
    y: i32,
    font: u32,
    text: *const u8,
) {
    if let (Some(canvas), Some(text)) = (canvas_of(me), c_text(text)) {
        canvas.text_in(x, y, font, text);
    }
}
unsafe extern "C" fn text_width_in<S: Surface>(
    me: *const CCanvas<S>,
    font: u32,
    text: *const u8,
) -> i32 {
    match (canvas_of(me), c_text(text)) {
        (Some(canvas), Some(text)) => canvas.text_width_in(font, text),
        _ => 0,
    }
}
unsafe extern "C" fn blit<S: Surface>(
    me: *const CCanvas<S>,
    columns: *const u32,
    w: u32,
    h: u32,
    x: i32,
    y: i32,
) {
    if let (Some(canvas), false) = (canvas_of(me), columns.is_null()) {
        canvas.blit(core::slice::from_raw_parts(columns, w as usize), h, x, y);
    }
}
unsafe extern "C" fn text_height_in<S: Surface>(me: *const CCanvas<S>, font: u32) -> i32 {
    canvas_of(me).map_or(0, |canvas| canvas.text_height_in(font))
}
unsafe extern "C" fn glyph<S: Surface>(
    me: *const CCanvas<S>,
    glyph: *const u8,
    frame: u32,
    x: i32,
    y: i32,
) {
    if let Some(canvas) = canvas_of(me) {
        if let Some(shape) = Shape::read(DevAddr::of_abi_addr(glyph).get()) {
            canvas.glyph(&shape, frame as usize, x, y);
        }
    }
}

#[cfg(test)]
mod tests;
