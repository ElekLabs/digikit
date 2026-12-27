//! The directory and the binding list of the system package (docs/plans/extensible-architecture.md 4.4): what the loaded modules offer and what controls it, for the services that ask
//! through `CoreApi` (`bindings_revision`, `bindings`, `actions`, `action`, `fire`). One file per noun:
//!
//! - `module_bindings`: [`ModuleBindings`], a checked view of one module's actions and default bindings in its own image. Only `ModuleBindings::parse` makes one.
//! - `directory`: [`Directory`], the views the loader published and the one place that runs an action as its module.
//! - `load_order`: `LoadOrder`, the records of the live modules, the first loaded first: who keeps keys that clash.
//! - `binding_list`: [`BindingList`], the pure resolver of `rows` over the directory.
//! - `reason`: why a module's tables are refused. `source`: a kind and four bytes. `unplaced`: [`Unplaced`], a staged file's reads through `module-tables` (also the menu row's).
//!
//! The directory belongs to the UI task and no interrupt is masked for it: the loader writes it there (the boot hook, which runs in the main-OS task, the UI task itself; the live
//! jobs and the DSP steps of the UI loop) and a service reads it there. A call of `CoreApi` from another task is refused (the resident core knows the task). `admit` (after
//! placement, before `init`: a refusal is the load's `E_FORMAT`, or `E_TABLE_FULL` when the shortcuts are full), `publish` (live) and `withdraw` (failed or gone) are the loader's. A service only reads. The core pushes
//! nothing and calls no service.

mod binding_list;
mod directory;
mod load_order;
mod module_bindings;
mod reason;
mod source;
mod totals;
mod unplaced;

pub(crate) use binding_list::BindingList;
pub(crate) use directory::Directory;
pub(crate) use module_bindings::ModuleBindings;
pub(crate) use reason::{Reason, Refusal, Table};
pub(in crate::package) use unplaced::Unplaced;

use crate::package::core_api::REAL_CORE;
use crate::package::resident::state::on_other_task;
use core::cell::RefCell;
use core::ptr::NonNull;
use dkrt_abi::binding::{ActionInfo, ActionRow, BindingRow, ModuleId, SourceKind, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::image::Head;
use dkrt_abi::provider::Status;
use dkrt_abi::ui_task::UiTask;
use dkrt_sdk::E_CONTEXT;

/// The directory of the device: the UI task's alone. All zero is empty, so it is `.bss`.
static DIRECTORY: UiTask<RefCell<Directory>> = UiTask::new(RefCell::new(Directory::new()));

/// Run `f` on the directory. `f` runs no module code, so the borrow never nests.
fn with<R>(f: impl FnOnce(&mut Directory) -> R) -> R {
    f(&mut DIRECTORY.get().borrow_mut())
}

/// `with` for a `CoreApi` call: `E_CONTEXT` from another task than the UI task.
fn read<R>(f: impl FnOnce(&Directory) -> R) -> Result<R, Status> {
    if on_other_task() {
        return Err(E_CONTEXT);
    }
    Ok(with(|directory| f(directory)))
}

/// Parse and hold the tables of the module in record `rec`, whose module id is `name` and whose image is the `len` bytes at `image`, placed at `base`, with the `EXPORTS` items
/// `exports` of its header table. A refusal is logged once and returned: the loader refuses the module (`Refusal::status`) and the rest of the card loads.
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
    let held = ModuleBindings::parse(module, image, base, len, exports)
        .and_then(|b| with(|directory| directory.hold(rec, b)));
    logged(core, rec, held)
}

/// Would `admit` take the tables of a file about to replace the module in record `rec`? Asked before anything is taken down, over the file's unplaced image
/// (`ModuleBindings::parse_staged`, `Directory::admits`). Nothing is held or changed; a refusal is logged as a load's is.
///
/// # Safety
/// As `ModuleBindings::parse_staged`: the staged file at `file` with the header `head`.
pub(crate) unsafe fn would_admit<C: CoreApi>(
    core: &C,
    rec: usize,
    name: &[u8],
    file: *const u8,
    head: &Head,
    exports: &[u8],
) -> Result<(), Refusal> {
    let module = ModuleId(dkheader::name_hash_bytes(name));
    let judged = ModuleBindings::parse_staged(module, file, head, exports)
        .and_then(|b| with(|directory| directory.admits(rec, &b)));
    logged(core, rec, judged)
}

/// `result`, with its refusal logged for the module in record `rec` (also the menu row's: `menu_rows`).
pub(in crate::package) fn logged<C: CoreApi>(
    core: &C,
    rec: usize,
    result: Result<(), Refusal>,
) -> Result<(), Refusal> {
    if let Err(refusal) = result {
        let [table, entry, reason, limit] = refusal.log_args();
        // SAFETY: a log record of plain words.
        unsafe {
            core.log(
                dkrt_sdk::logk::BINDINGS_REFUSED,
                dkrt_sdk::logk::F_ERROR,
                [rec as u32 + 1, table, entry, reason, limit],
            )
        };
    }
    result
}

/// Test only: no module published or held, as when no record is in use, and no UI task noted.
#[cfg(test)]
pub(crate) fn reset() {
    crate::resident_query::reset();
    with(|directory| *directory = Directory::new())
}

/// The module in record `rec` is live.
pub(crate) fn publish(rec: usize) {
    with(|directory| directory.publish(rec))
}

/// The module in record `rec` failed to load or is gone.
pub(crate) fn withdraw(rec: usize) {
    with(|directory| directory.withdraw(rec))
}

/// `CoreApi::bindings_revision`. 0 from another task than the UI task.
pub(crate) fn revision() -> u32 {
    read(Directory::revision).unwrap_or(0)
}

/// `CoreApi::bindings`.
pub(crate) fn rows(kind: u8, from: u32, out: &mut [BindingRow]) -> Result<usize, Status> {
    read(|directory| BindingList::over(directory).rows(SourceKind(kind), from as usize, out))
}

/// `CoreApi::actions`.
pub(crate) fn actions(from: u32, out: &mut [ActionRow]) -> Result<usize, Status> {
    read(|directory| directory.actions(from as usize, out))
}

/// `CoreApi::action`.
pub(crate) fn action(target: TargetId, out: &mut ActionInfo) -> i32 {
    read(|directory| directory.action(target, out)).unwrap_or_else(|refused| refused)
}

/// `CoreApi::fire`.
pub(crate) fn fire(target: TargetId, index: u32, down: bool) -> i32 {
    if on_other_task() {
        return E_CONTEXT;
    }
    Directory::fire(DIRECTORY.get(), &REAL_CORE, target, index, down)
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
