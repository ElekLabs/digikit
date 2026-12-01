/// Whether the rows a service wrote are idle, so its memory may be freed ([`PlatformTables::quiet`](crate::PlatformTables::quiet)). A module wrote none: its answer is always `Yes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    /// No row of the package is waiting: free its memory.
    Yes,
    /// A row `remove_owner` vacated is not free yet: ask again after the next sweep.
    Wait,
    /// A row did not settle within [`STUCK_POLLS`](crate::STUCK_POLLS) UI passes: keep the memory until restart.
    Stuck,
}
