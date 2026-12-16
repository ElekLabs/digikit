//! SPIKE (throwaway): invalidates the SHOT waveform page at `HZ` of block-clock time while it is the drawn page.
pub const HZ: u32 = 0;
pub static mut VIEW: usize = 0;
pub static mut WAVE: bool = false;
pub static mut LAST: u32 = 0;

pub unsafe fn on_draw(view: *const u8, handled: bool) {
    WAVE = handled;
    if handled {
        VIEW = view as usize;
    }
}

pub unsafe fn tick(blocks: u32) {
    if HZ == 0 || !WAVE {
        return;
    }
    if blocks.wrapping_sub(LAST) >= 1500 / HZ {
        LAST = blocks;
        crate::native::spike_invalidate(VIEW as *const u8);
    }
}
