use core::cell::Cell;
use dkrt_tables::ReaderClock;

/// The UI passes, as a test counts them. Starts at 0.
#[derive(Default)]
pub struct FakeClock {
    passes: Cell<u32>,
}

impl FakeClock {
    /// `n` UI passes go by.
    pub fn pass(&self, n: u32) {
        self.passes.set(self.passes.get() + n);
    }
}

impl ReaderClock for FakeClock {
    fn passes(&self) -> u32 {
        self.passes.get()
    }
}
