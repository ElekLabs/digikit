//! When a page is drawn again for data it may wait for. A page is otherwise drawn on input or while a voice sounds. A peak window or an overview that was counted and an entry
//! that became READY set one flag; an error or a busy store sets nothing. The file's tick takes the flag `PERIOD_BLOCKS` of block-clock time at the earliest after the redraw
//! before, so whatever a draw asks for, this service has its page drawn at most four times a second.
use dkrt_sdk::time::BLOCKS_PER_SECOND;

/// A quarter of a second of the block clock.
pub const PERIOD_BLOCKS: u32 = BLOCKS_PER_SECOND / 4;

/// All-zero bytes are the start.
pub(crate) struct Redraws {
    /// Data has arrived and no redraw was asked for it yet.
    arrived: bool,
    /// The block clock at the redraw before.
    at: u32,
}

impl Redraws {
    pub(crate) const fn new() -> Redraws {
        Redraws {
            arrived: false,
            at: 0,
        }
    }

    pub(crate) fn arrived(&mut self) {
        self.arrived = true;
    }

    /// Is a redraw to be asked for now, at block clock `blocks` (0: no reading, the flag waits for one)?
    pub(crate) fn take(&mut self, blocks: u32) -> bool {
        let due = self.arrived && blocks != 0 && blocks.wrapping_sub(self.at) >= PERIOD_BLOCKS;
        if due {
            self.arrived = false;
            self.at = blocks;
        }
        due
    }
}
