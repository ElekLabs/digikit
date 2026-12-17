//! The block clock of the stories: `dk_time_blocks`, the import the SDK components read (<dk/core/time.h>). A story never lets time pass, so its goldens do not depend on when it
//! was drawn; it shows a scrolling text at a chosen moment with `dk_scroll_text_wind` instead.

/// Always 0: no time passes between two readings.
#[no_mangle]
pub extern "C" fn dk_time_blocks() -> u32 {
    0
}
