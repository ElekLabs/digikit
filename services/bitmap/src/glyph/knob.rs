//! The firmware side of a glyph: one frame as a one-band `Bitmap` over the frame's columns and its mask, blitted by the stock blit onto the bitmap of the cell paint.
use super::{draw, Blit, Entry, Shape, Stock};

/// The stock blit (`cf.draw.fn.blit`): `(dst, src, x, y, centre)`, copying the 1 bpp bitmap `src` onto `dst`.
pub type BlitFn = unsafe extern "C" fn(*mut u8, *mut u8, i32, i32, u8);

/// The firmware's `Bitmap` as the blit reads it: the vtable of the canvas it is blitted onto (the blit takes its row routine from it), width, height, the 32-row bands per column and the
/// pixel and mask planes (words are 32 bits as on the ColdFire).
#[repr(C)]
struct FlatBitmap {
    vptr: u32,
    width: u32,
    height: u32,
    bands: u32,
    pixels: u32,
    mask: u32,
}

/// A firmware bitmap as the destination of a blit: the cell paint's bitmap, or the clipped bitmap of a native page.
pub struct BitmapStock {
    bitmap: *mut u8,
    blit: BlitFn,
}
impl BitmapStock {
    pub fn new(bitmap: *mut u8, blit: BlitFn) -> Self {
        BitmapStock { bitmap, blit }
    }
}

impl Stock for BitmapStock {
    fn blit(&mut self, b: &Blit<'_>) {
        // the source is a one-band bitmap, of the canvas's own vtable
        let vptr = unsafe { core::ptr::read_volatile(self.bitmap as *const u32) };
        let mut src = FlatBitmap {
            vptr,
            width: b.columns.len() as u32,
            height: b.height,
            bands: 1,
            // ast-grep-ignore: no-raw-device-address -- device only: the frames are in a module image for the firmware blit; bitmap takes no dkrt-abi edge (it would move the constants of the objects)
            pixels: b.columns.as_ptr() as usize as u32,
            // ast-grep-ignore: no-raw-device-address -- device only, as above
            mask: b.mask.as_ptr() as usize as u32,
        };
        // a firmware that has no such function leaves its address 0 (the black box keeps the test: the address of a linked function is never 0 to the compiler)
        #[allow(
            clippy::fn_to_numeric_cast_any,
            reason = "the address of a function the firmware may not have, as the word the linker left (0 or not); a pointer cast moves the objects of the services that blit"
        )]
        if core::hint::black_box(self.blit as usize) != 0 {
            unsafe {
                (self.blit)(
                    self.bitmap,
                    &mut src as *mut FlatBitmap as *mut u8,
                    b.x,
                    b.y,
                    0,
                )
            }
        }
    }
}

/// The stock knob function (`ParameterSet::vfunc_24`, `cf.page.fn.param_set_knob`): `(this, code, value, fd, value2, bitmap, x, y)`.
pub type StockKnobFn = unsafe extern "C" fn(*mut u8, u32, i32, u32, i32, *mut u8, i32, i32);

/// The arguments of the knob call of the cell paint: `this` (the `ParameterSet`), the parameter code, its value (raw, unit times 256), the `fd` word, the second value, the cell paint's bitmap and
/// the position `(x, y)` (`y` is the paint's plus 7).
#[derive(Clone, Copy)]
pub struct KnobCall {
    pub this: *mut u8,
    pub code: u32,
    pub value: i32,
    pub fd: u32,
    pub value2: i32,
    pub bitmap: *mut u8,
    pub x: i32,
    pub y: i32,
}

/// The knob method of a class a service has taken: draws the glyph of `entry` (the service's glyph of `call.code`, if it has one) with `blit`, or makes the stock call `stock` with the
/// same arguments, which draws the stock knob. An entry whose glyph cannot be read is drawn by the stock function too.
///
/// # Safety
/// `entry.glyph` is the address of a `dk_glyph` in a loaded module's image; `call` holds the arguments the cell paint passed.
pub unsafe fn knob(call: KnobCall, entry: Option<Entry>, blit: BlitFn, stock: StockKnobFn) {
    if let Some(entry) = entry {
        if let Some(shape) = Shape::read(entry.glyph) {
            let mut canvas = BitmapStock::new(call.bitmap, blit);
            draw(
                &shape,
                entry.min,
                entry.max,
                call.value,
                &mut canvas,
                call.x,
                call.y,
            );
            return;
        }
    }
    // a firmware that has no such function leaves its address 0
    #[allow(
        clippy::fn_to_numeric_cast_any,
        reason = "the address of a function the firmware may not have, as the word the linker left (0 or not); a pointer cast moves the objects of the services that blit"
    )]
    if core::hint::black_box(stock as usize) != 0 {
        stock(
            call.this,
            call.code,
            call.value,
            call.fd,
            call.value2,
            call.bitmap,
            call.x,
            call.y,
        )
    }
}
