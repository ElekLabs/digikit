//! The directory and the binding list of the system package (docs/plans/extensible-architecture.md 4.4): what the loaded modules offer and what controls it, for the services that ask
//! through `CoreApi` (`bindings_revision`, `bindings`, `action`, `fire`). One file per noun:
//!
//! - `module_bindings`: [`ModuleBindings`], a checked view of one module's actions and default bindings in its own image. Only `ModuleBindings::parse` makes one.
//! - `directory`: [`Directory`], the views the loader published and the one place that runs an action as its module.
//! - `binding_list`: [`BindingList`], the pure resolver of `rows` over the directory.
//! - `reason`: why a module's tables are refused. `source`: a kind and four bytes. `module_memory`: the checked reads of a module's image.
//!
//! The loader's task writes the directory (a `Shared` cell, so a read from any task is whole): `admit` (after placement, before `init`: a refusal is the load's `E_FORMAT`), `publish` (live) and `withdraw` (failed or gone). A service
//! only reads. The core pushes nothing and calls no service.

mod binding_list;
mod directory;
mod module_bindings;
mod module_memory;
mod reason;
mod source;

pub(crate) use binding_list::BindingList;
pub(crate) use directory::Directory;
pub(crate) use module_bindings::ModuleBindings;
pub(crate) use reason::Refusal;

use crate::package::core_api::REAL_CORE;
use core::ptr::NonNull;
use dkrt_abi::binding::{ActionInfo, BindingRow, ModuleId, SourceKind, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::shared::Shared;

/// The directory of the device. It is a `Shared` cell: the loader's task writes it and any task may read it, each in a short section with interrupts masked.
static DIRECTORY: Shared<Directory> = Shared::new(Directory::new());

/// Run `f` on the directory in a masked section: bounded work over the module records and their checked tables, no module code. A view is read only here (see `directory`).
fn with<R>(f: impl FnOnce(&mut Directory) -> R) -> R {
    DIRECTORY.with(&REAL_CORE, f)
}

/// Parse and hold the tables of the module in record `rec`, whose module id is `name` and whose image is the `len` bytes at `image`, placed at `base`, with the `EXPORTS` items
/// `exports` of its header table. A refusal is logged once and returned: the loader refuses the module (`E_FORMAT`) and the rest of the card loads.
///
/// # Safety
/// The image stays readable until `withdraw(rec)`.
pub(crate) unsafe fn admit<C: CoreApi>(
    core: &C,
    rec: usize,
    name: &[u8],
    image: NonNull<u8>,
    base: u32,
    len: u32,
    exports: &[u8],
) -> Result<(), Refusal> {
    let module = ModuleId(dkheader::name_hash_bytes(name));
    // the parse reads the module's image and takes its time: it runs outside the masked section
    let held = ModuleBindings::parse(module, image, base, len, exports)
        .and_then(|b| with(|directory| directory.hold(rec, b)));
    if let Err(refusal) = held {
        let [table, entry, reason] = refusal.log_args();
        // SAFETY: a log record of plain words.
        unsafe {
            core.log(
                dkrt_sdk::logk::BINDINGS_REFUSED,
                dkrt_sdk::logk::F_ERROR,
                [rec as u32 + 1, table, entry, reason, 0],
            )
        };
    }
    held
}

/// Test only: no module published or held, as when no record is in use.
#[cfg(test)]
pub(crate) fn reset() {
    // SAFETY: a test holds the lock of the package, so nothing else uses the cell.
    unsafe { DIRECTORY.set_unmasked(Directory::new()) }
}

/// The module in record `rec` is live.
pub(crate) fn publish(rec: usize) {
    with(|directory| directory.publish(rec))
}

/// The module in record `rec` failed to load or is gone.
pub(crate) fn withdraw(rec: usize) {
    with(|directory| directory.withdraw(rec))
}

/// `CoreApi::bindings_revision`.
pub(crate) fn revision() -> u32 {
    with(|directory| directory.revision())
}

/// `CoreApi::bindings`.
pub(crate) fn rows(kind: u8, from: u32, out: &mut [BindingRow]) -> usize {
    with(|directory| BindingList::over(directory).rows(SourceKind(kind), from as usize, out))
}

/// `CoreApi::action`.
pub(crate) fn action(target: TargetId, out: &mut ActionInfo) -> i32 {
    with(|directory| directory.action(target, out))
}

/// `CoreApi::fire`: the directory is looked at and let go before the module runs.
pub(crate) fn fire(target: TargetId, index: u32, down: bool) -> i32 {
    match with(|directory| directory.resolve(target, down)) {
        Ok(Some(call)) => call.run(&REAL_CORE, index),
        Ok(None) => dkrt_sdk::OK,
        Err(status) => status,
    }
}

#[cfg(test)]
mod fixture;
