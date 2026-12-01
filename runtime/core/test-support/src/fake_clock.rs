use core::cell::Cell;
use dkrt_tables::ReaderClock;

/// The tasks that read a table, as a test sets them: parked or not. Starts not parked (no park facts: a task-read row is never idle).
#[derive(Default)]
pub struct FakeClock {
    parked: Cell<bool>,
}

impl FakeClock {
    /// Every task of the park list is parked from now on, or not.
    pub fn park(&self, parked: bool) {
        self.parked.set(parked);
    }
}

impl ReaderClock for FakeClock {
    fn tasks_parked(&self) -> bool {
        self.parked.get()
    }
}
