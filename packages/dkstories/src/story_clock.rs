//! The block clock of the stories: `dk_time_blocks`, the import the SDK components read (<dk/core/time.h>). The clock stands at 0 when a story starts, so a plain story's golden does not depend on
//! when it was drawn. A key-script story (`script_player.rs`) moves it to the moment its script reached before it draws, and the runner puts it back to 0 before the next story (`Draw::run`).
use std::cell::Cell;

thread_local! {
    static NOW: Cell<u32> = const { Cell::new(0) };
}

/// Puts the clock at `blocks`.
pub fn set(blocks: u32) {
    NOW.with(|now| now.set(blocks));
}

/// Puts the clock back to 0, where every story starts.
pub fn reset() {
    set(0);
}

/// The reading of the clock: 0 unless a script moved it.
#[no_mangle]
pub extern "C" fn dk_time_blocks() -> u32 {
    NOW.with(Cell::get)
}
