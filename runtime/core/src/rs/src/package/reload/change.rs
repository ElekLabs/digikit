//! What one call of an unload or of a service reload did ([`Change`]), so that `E_BUSY` means one thing: nothing changed.

/// The answer of `Ops::unload` and `Ops::reload_service`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Nothing changed and the old copy is whole: `E_BUSY` may be asked again, another status is final.
    Unchanged(i32),
    /// The old copy is unpublished and not gone yet: the manager's `step` ends it, within its pass limit. Ask again.
    Waiting,
    /// Over, with `OK` or why not (`E_RELOAD_RETAINED`: it needs a restart).
    Over(i32),
}
