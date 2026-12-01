/// Whether the rows a package used are idle, so its memory may be freed ([`PlatformTables::quiet`](crate::PlatformTables::quiet)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    /// No row names the package: free its memory.
    Yes,
    /// A vacated row or a parked row still names it: ask again after the next sweep.
    Wait,
    /// A row did not become idle within [`STUCK_POLLS`](crate::STUCK_POLLS) sweeps: keep the memory until restart.
    Stuck,
}
