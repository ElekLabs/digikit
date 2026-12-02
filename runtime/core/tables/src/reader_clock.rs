/// What the table may observe of its readers: the UI passes that have gone by.
pub trait ReaderClock {
    /// The number of UI passes since boot (the real clock is `ui_passes`, counted once per pass before the manager's step). Only differences are used, and only the low 16 bits.
    fn passes(&self) -> u32;
}
