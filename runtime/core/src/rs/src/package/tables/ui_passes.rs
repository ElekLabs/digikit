use core::cell::Cell;
use dkrt_tables::ReaderClock;

/// The reader clock: the UI passes since boot, counted once per pass before the manager's step ([`Rt::dsp_step`](crate::package::lifecycle)). A table's grace is counted in these.
pub(crate) struct UiPasses(Cell<u32>);

impl UiPasses {
    pub(crate) const fn new() -> UiPasses {
        UiPasses(Cell::new(0))
    }

    /// One UI pass has begun.
    pub(crate) fn pass(&self) {
        self.0.set(self.0.get().wrapping_add(1));
    }
}

impl ReaderClock for UiPasses {
    fn passes(&self) -> u32 {
        self.0.get()
    }
}
