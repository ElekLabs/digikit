//! The block clock of the stories: `dk_time_blocks`, the import the SDK components read (<dk/core/time.h>). A story never lets time pass, so its goldens do not depend on when it
//! was drawn. Time stands still in stories: a value peek never expires there (the peek of `CellPage` ends on an advancing `now`, tested in dkcontrols) and a scrolling text is shown at a
//! chosen moment with `dk_scroll_text_wind`; it shows a scrolling text at a chosen moment with `dk_scroll_text_wind` instead.

/// Always 0: no time passes between two readings.
#[no_mangle]
pub extern "C" fn dk_time_blocks() -> u32 {
    0
}
