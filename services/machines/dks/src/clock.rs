//! The block clock the service reads (`dk_time_blocks`, an SDK import of the runtime): 1500 a second, wrapping, 0 without a counter. A host build has no import to link: it reads 0.

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_time_blocks() -> u32;
}

/// The block clock reading.
pub fn blocks() -> u32 {
    #[cfg(target_arch = "m68k")]
    // SAFETY: reads one word, callable from any task (<dk/core/time.h>)
    unsafe {
        dk_time_blocks()
    }
    #[cfg(not(target_arch = "m68k"))]
    0
}
