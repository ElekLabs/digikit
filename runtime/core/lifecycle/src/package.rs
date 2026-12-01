//! What the package manager needs from outside, per package: memory, linking, code, firmware entries and the manifest. The runtime provides the
//! real ones and [`crate::fake`] provides recording ones (docs/plans/runtime-contract-and-lifecycle.md, section 7).
//!
//! - `manifest`: [`Manifest`], the header tables and declared data of the packages.
//! - `memory`: [`PackageMemory`], where a package's code and data live.
//! - `linker`: [`Linker`], import binding against live services.
//! - `code`: [`PackageCode`], the calls into a package's own code (a service's parts, a module's init and fini).
//! - `installer`: [`PackageInstaller`], entries into firmware, implemented by [`crate::Installers`].

mod code;
mod installer;
mod linker;
mod manifest;
mod memory;

pub use code::PackageCode;
pub use installer::PackageInstaller;
pub use linker::Linker;
pub use manifest::Manifest;
pub use memory::PackageMemory;
