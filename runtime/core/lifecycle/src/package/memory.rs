use crate::PackageId;
use dkrt_abi::provider::{Status, Step};

/// Gives a package its memory: the code and data of its file. `place` is the first bring-up step, `free` the last take-down step.
pub trait PackageMemory {
    /// Place `package`; the answer is its base address, which the linker binds against. On an error nothing stays placed.
    fn place(&mut self, package: PackageId) -> Result<u32, Status>;

    /// Release what `place` gave, the last step of a package that leaves. `Step::Pending` means something of it still runs and nothing was released: the manager
    /// calls again on later passes. Called until it answers `Done`, once for each package that was placed and not retained.
    #[must_use]
    fn free(&mut self, package: PackageId) -> Step;

    /// Keep what `place` gave until restart, and count it as used: rows that did not become idle may still be read through it. Called instead of `free` for a package whose rows are stuck.
    /// The default keeps the block as it is.
    fn retain(&mut self, _package: PackageId) {}
}
