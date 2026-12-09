//! The glyphs of effect parameters (docs/design/design-system.md section 5): the service hands each knob's `dk_glyph` to the machines service, which owns the one glyph table and
//! the blit in the stock knob cell (`dk_machine_glyph_set`, an export of the machines service file; the fx service file requires it). The call is made when an effect's page is
//! applied and taken back when it is removed, so no entry outlives the module's image.
use core::sync::atomic::{AtomicUsize, Ordering};

/// `dk_machine_glyph_set(code, glyph, min, max)`.
pub type SetFn = unsafe extern "C" fn(u32, *const u8, i32, i32);

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_machine_glyph_set(code: u32, glyph: *const u8, min: i32, max: i32);
}

/// A test's stand-in for the machines service (0: the real export; a host build has no machines service, so no call is made).
static SINK: AtomicUsize = AtomicUsize::new(0);

/// Give the calls to `f` (a host test) instead of the machines service.
pub fn bind_for_test(f: Option<SetFn>) {
    SINK.store(f.map_or(0, |f| f as usize), Ordering::Relaxed);
}

/// Give parameter code `code` the glyph at `glyph` over the raw range `min` to `max`, or take it away (a null glyph).
pub fn set(code: u32, glyph: u32, min: i32, max: i32) {
    let sink = SINK.load(Ordering::Relaxed);
    if sink != 0 {
        // SAFETY: only `bind_for_test` stores here, with a function of this type
        let f: SetFn = unsafe { core::mem::transmute(sink) };
        unsafe { f(code, glyph as usize as *const u8, min, max) };
        return;
    }
    #[cfg(target_arch = "m68k")]
    // SAFETY: the export of the machines service this file requires
    unsafe {
        dk_machine_glyph_set(code, glyph as usize as *const u8, min, max)
    };
}

/// The glyphs of the knobs `0..n` of the page whose first parameter code is `first`: knob `j` is code `first + j`, its value the raw 0 to `raw_max` of the kit's array.
pub fn register(first: u32, glyphs: &[u32], n: usize, raw_max: i32) {
    for (j, &g) in glyphs.iter().take(n).enumerate() {
        if g != 0 {
            set(first + j as u32, g, 0, raw_max);
        }
    }
}

/// Take back the glyphs of the `words` codes from `first` (a page's knobs and its MIX).
pub fn forget(first: u32, words: usize) {
    for j in 0..words {
        set(first + j as u32, 0, 0, 0);
    }
}

#[cfg(test)]
mod tests;
