//! Parameter glyphs over the firmware: the entry the hook of the cell paint calls (`dks_glyph_draw`) and the export the fx service registers its glyphs with
//! (`dk_machine_glyph_set`). The logic (the table, the frame a value picks, the blit) is `dkrt_svc_machines::glyph`; this file is the firmware's side: the stock blit over a
//! one-band source bitmap. The glyph is looked up in the owner, then read and drawn outside it.
use dkrt_svc_machines::glyph::{draw, Blit, Shape, Stock};
use dkrt_svc_machines::native_page::Bitmap;

/// The stock blit (`cf.draw.fn.blit`) of the glyph's pixel words onto the cell paint's bitmap. A host build has no firmware.
#[cfg(target_arch = "m68k")]
unsafe fn firmware_blit(dst: *mut u8, src: *mut u8, x: i32, y: i32) {
    crate::guard::call_if_bound(dkfw::draw::blit as usize, (), || {
        dkfw::draw::blit(dst, src, x, y, 0)
    })
}
#[cfg(not(target_arch = "m68k"))]
unsafe fn firmware_blit(_: *mut u8, _: *mut u8, _: i32, _: i32) {}

/// The cell paint's bitmap as the blit's destination.
struct Canvas(*mut u8);

impl Stock for Canvas {
    fn blit(&mut self, b: &Blit<'_>) {
        // the source is a one-band bitmap over the frame's columns and its mask, of the canvas's own vtable (the blit takes its row routine from it)
        let vptr = unsafe { core::ptr::read_volatile(self.0 as *const u32) };
        let mut src = Bitmap::flat(
            vptr,
            b.columns.len() as u32,
            b.height,
            b.columns.as_ptr() as usize as u32,
            b.mask.as_ptr() as usize as u32,
        );
        unsafe { firmware_blit(self.0, &mut src as *mut Bitmap as *mut u8, b.x, b.y) }
    }
}

/// The hook of the cell paint's knob call: draws the glyph of parameter `code` for its value `raw` into `bitmap` at the cell's `(x, y)` and answers 1, or answers 0 so the stock
/// knob is drawn. Without an owner, or a glyph the service cannot read, the answer is 0.
#[no_mangle]
pub unsafe extern "C" fn dks_glyph_draw(
    code: u32,
    raw: i32,
    bitmap: *mut u8,
    x: i32,
    y: i32,
) -> u32 {
    let Some(Some(entry)) = crate::DK_SVC_OWNER.with(|m| m.glyphs().find(code)) else {
        return 0;
    };
    // SAFETY: the entry is the glyph of a loaded module: its parameter rows, which `detach` clears with the entry, are in the table
    let Some(shape) = Shape::read(entry.glyph) else {
        return 0;
    };
    draw(&shape, entry.min, entry.max, raw, &mut Canvas(bitmap), x, y);
    1
}

/// `dk_machine_glyph_set`: give parameter code `code` the glyph `glyph` over the range `min` to `max` (raw, unit times 256), or take it away with a null glyph. The fx service
/// registers its parameters' glyphs here, so there is one table and one blit. A table that is full or a service with no owner changes nothing.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_machine_glyph_set(code: u32, glyph: *const u8, min: i32, max: i32) {
    crate::DK_SVC_OWNER.with(|m| m.glyphs().set(code, glyph as usize as u32, min, max));
}
