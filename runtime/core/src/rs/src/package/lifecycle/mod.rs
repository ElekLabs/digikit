//! The package manager of the runtime (docs/plans/runtime-contract-and-lifecycle.md, RC2), over the package graph of `dkrt-lifecycle`: the runtime's real
//! implementations of its seams. One file per seam; each is a thin adapter over the loader's own steps (`loader/package.rs`), which are the functions the old boot loops ran.
//! The boot (`boot.rs`) and the live job (`reload/`) run through the manager (`rt`).
//!
//! - `session`: [`Session`], the state the seams of one manager share (the loader, the checked file between place and activate, the entries of the package that just started).
//! - `package_memory`: [`RtPackageMemory`], place and free the image of a package.
//! - `linker`: [`RtLinker`], resolve the imports of a package against the services of its needs.
//! - `package_code`: [`RtPackageCode`], `init` and `fini` of a module, the lifecycle calls into the rows of a service.
//! - `install`: [`RtColdFire`] and [`RtSharc`], the two backends of the `Installers` the manager installs entries through.
//! - `rt`: [`Rt`], the manager over the seams for the whole run: the boot's load and its report, the live job's load, unload and reload of a module, the DSP step.
//! - `trace`: [`RtTrace`], the lifecycle events of the seams over the event log, and the emit function the live job and the installer's gate use.
//! - `reload`: the reload of a service and its consumers, one call of the live job (`Rt::reload_closure`).
//! - `carried_state`: [`CarriedState`], the state a reload of a service hands to its next copy.
//! - `reload_state`: [`ReloadState`], where a reload of a service stands.
//! - `fit_check`: the ledger's verdict on a module's reload or load before anything is taken down (`Rt::reload_check`, `Rt::live_check_load`).
//! - `codes`: the load status of each manager refusal (the codes the loader gave before).
//! - `manifest`: [`RtManifest`], the header tables of the selected packages and the services they need.
//! - `pool_sheet`: [`PoolSheet`], the pools and claims of those tables as the ledger takes them; `pool_figures`: the figures of one service pool, for CAPACITY.
//!
//! A package id is a loader record (`loader/package.rs`): the module of the selection index with the same number below `PROVIDER_BASE`, the provider the search found
//! at that position from there.
//!
//! The unit tests of the seams are `loader/tests/seam_tests.rs` and the assembly tests over the real packed files are `assembly_tests` here (the graph from the
//! tables) and `loader/tests/manager_assembly_tests.rs` (the manager over the seams): both need the loader's own fakes and fields, which only its tests see.

mod carried_state;
mod codes;
mod fit_check;
mod holder;
mod install;
mod linker;
mod manifest;
mod package_code;
mod package_memory;
mod pending_watch;
mod platform_set;
mod pool_figures;
mod pool_sheet;
mod reload;
mod reload_state;
mod rt;
mod service_claims;
mod service_copy;
mod session;
mod trace;

pub(crate) use codes::{code_of, graph_detail};
pub(crate) use holder::dkrt_holder;
#[cfg(test)]
pub(crate) use holder::holder_of;
pub(crate) use install::{RtColdFire, RtInstallers, RtSharc};
pub(crate) use linker::RtLinker;
pub(crate) use manifest::RtManifest;
pub(crate) use package_code::RtPackageCode;
pub(crate) use package_memory::RtPackageMemory;
pub(crate) use platform_set::PlatformSet;
pub(crate) use pool_figures::{claim_words, dsp_load, pool_row_at, pool_shape_at, CLAIM_WORDS_MAX};
#[cfg(test)]
pub(crate) use pool_sheet::PoolSheet;
#[cfg(test)]
pub(crate) use rt::test_up;
pub(crate) use rt::{boot, dsp_step, get};
#[cfg(test)]
pub(crate) use rt::{verdict_of, Manager, Rt};
pub(crate) use service_claims::{claim as claim_service_pool, release as release_service_pool};
pub(crate) use session::Session;
pub(crate) use trace::{
    emit as trace_emit, on as trace_on, stem_hash, traced_seams, RtTrace,
    NO_PACKAGE as TRACE_NO_PACKAGE,
};

#[cfg(test)]
mod assembly_tests;
