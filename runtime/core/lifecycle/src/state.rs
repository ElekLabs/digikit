/// Where a package is in its life (plan section 8.1). A package reaches `Active` one state at a time; a failure unwinds the states it reached. A package that
/// leaves goes through the states from `Detaching` on, one for each step that may answer "not yet"; [`PackageManager::step`](crate::PackageManager::step) asks
/// again until it is gone. The order of the variants is the order of a life: a take-down compares states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Memory is given.
    Placed,
    /// Imports are bound to live services.
    Linked,
    /// The package's object exists (a service declared its resources, a module ran its init).
    Started,
    /// Its claims are in the ledger.
    Claimed,
    /// Its entries are in firmware.
    Installed,
    /// Public: its exports and resident entry points are visible, its tick runs. Nothing is public before the entries are installed.
    Activated,
    /// The services it needs are attaching it over more than one UI pass (a payload install answered pending): [`PackageManager::step`](crate::PackageManager::step)
    /// calls them again. The package is live but not up: its failure takes its closure down.
    Attaching,
    /// Attached to every service it needs: up.
    Active,
    /// Its detach answered pending, or a service's own work goes on after its consumers left ([`PackageCode::can_stop`](crate::PackageCode::can_stop)): the take-down
    /// waits, and nothing of the package is unpublished or stopped yet.
    Detaching,
    /// Taken down as far as the restore of its entries: waiting for a retry.
    RestorePending,
    /// Unpublished and restored: waiting for the readers of its platform-table rows ([`PackageCode::quiet`](crate::PackageCode::quiet)). Nothing of the earlier
    /// steps is called again.
    Draining,
    /// Nothing reads it any more: waiting for its stop ([`PackageCode::stop`](crate::PackageCode::stop)).
    Stopping,
    /// Stopped and unbound: waiting for its memory to be free ([`PackageMemory::free`](crate::PackageMemory::free)).
    Freeing,
}
