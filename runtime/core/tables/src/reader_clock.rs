/// What the table may observe of the tasks that read it.
pub trait ReaderClock {
    /// Whether every task of the port file's park list is parked now (observed under the interrupt mask). Without park facts the answer is always `false`.
    fn tasks_parked(&self) -> bool;
}
