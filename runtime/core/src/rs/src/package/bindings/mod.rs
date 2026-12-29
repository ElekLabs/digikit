//! The directory and the binding list of the system package (docs/plans/extensible-architecture.md 4.4): what the loaded modules offer and what controls it, for the services that ask
//! through `CoreApi` (`bindings_revision`, `bindings`, `actions`, `action`, `fire`). One file per noun:
//!
//! - `module_bindings`: [`ModuleBindings`], a checked view of one module's actions and default bindings in its own image. Only `ModuleBindings::parse` makes one.
//! - `directory`: [`Directory`], the views the loader published and the one place that runs an action as its module.
//! - `load_order`: `LoadOrder`, the records of the live modules, the first loaded first: who keeps keys that clash.
//! - `module_calls`: the list's verbs as a module calls them (`dk_bindings_*`).
//! - `binding_list`: [`BindingList`], the pure resolver of `rows` over the directory and the user's changes.
//! - `user_bindings`: [`UserBindings`], the user's changes (`rebind`, `reset`, `of_module`, `project_changed`); `saved_bindings`: the saved form of one module's changes in one scope.
//! - `reason`: why a module's tables are refused. `source`: a kind and four bytes. `Unplaced` (`package::unplaced`): a staged file's reads (also the menu row's).
//!
//! The directory belongs to the UI task and no interrupt is masked for it: the loader writes it there (the boot hook, which runs in the main-OS task, the UI task itself; the live
//! jobs and the DSP steps of the UI loop) and a service reads it there. A call of `CoreApi` from another task is refused (the resident core knows the task). `admit` (after
//! placement, before `init`: a refusal is the load's `E_FORMAT`, or `E_TABLE_FULL` when the shortcuts are full), `publish` (live) and `withdraw` (failed or gone) are the loader's. A service only reads. The core pushes
//! nothing and calls no service.

mod binding_list;
mod declared_action;
mod directory;
mod load_order;
mod module_bindings;
pub(crate) mod module_calls;
mod reason;
mod saved_bindings;
mod source;
mod totals;
mod user_bindings;

pub(in crate::package) use crate::package::unplaced::Unplaced;
pub(crate) use binding_list::BindingList;
use declared_action::DeclaredAction;
pub(crate) use directory::Directory;
pub(crate) use module_bindings::ModuleBindings;
pub(crate) use reason::{Reason, Refusal, Table};
use user_bindings::{Sources, UserBindings};

use crate::package::core_api::REAL_CORE;
use crate::package::records;
use crate::package::resident::state::on_other_task;
use crate::package::settings::{settings, ProjectOverlay, ResidentRecord};
use crate::package::settings_overlay;
use core::cell::RefCell;
use core::ptr::NonNull;
use dkrt_abi::binding::{ActionInfo, ActionRow, BindingRow, ModuleId, SourceKind, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::image::Head;
use dkrt_abi::provider::Status;
use dkrt_abi::save_refusal::SaveRefusal;
use dkrt_abi::settings_scope::Scope;
use dkrt_abi::ui_task::UiTask;
use dkrt_abi::written_stores::WrittenStores;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::E_CONTEXT;

/// The directory of the device: the UI task's alone. All zero is empty, so it is `.bss`.
static DIRECTORY: UiTask<RefCell<Directory>> = UiTask::new(RefCell::new(Directory::new()));

/// The user's changes of the device: the UI task's alone. It holds a counter, in a cell, so a call out to the settings holds no borrow of it.
static USER: UiTask<UserBindings> = UiTask::new(UserBindings::new());

/// The module id of the loaded module `owner`, without its NUL.
fn module_name(owner: ModuleOwner) -> &'static [u8] {
    // SAFETY: the record of a module the directory published: its name is NUL-ended and stays while the module is loaded, and the directory lives no longer.
    unsafe {
        let name = records::module(usize::from(owner.id() - 1)).name.as_ptr();
        core::slice::from_raw_parts(name, dkrt_abi::mem::cstr_len(name, 31))
    }
}

/// Run `f` on what a change or a resolution reads: the directory (shared, so `f` may ask it again), the settings of the device and the module ids.
fn with_sources<R>(f: impl FnOnce(&Sources<'_, ProjectOverlay, ResidentRecord>) -> R) -> R {
    let directory = DIRECTORY.get().borrow();
    let settings = settings();
    f(&Sources {
        directory: &directory,
        settings: &settings,
        name: module_name,
        forgot: |owner, item| {
            // SAFETY: a log record of plain words.
            unsafe {
                REAL_CORE.log(
                    dkrt_sdk::logk::BINDINGS_FORGOTTEN,
                    dkrt_sdk::logk::F_ERROR,
                    [u32::from(owner.id()), item.0, 0, 0, 0],
                )
            };
        },
    })
}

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

/// `CoreApi::bindings_revision`: moves with a module's tables, with a change of the user's and with the project's values. 0 from another task than the UI task.
pub(crate) fn revision() -> u32 {
    read(|directory| directory.revision().wrapping_add(USER.get().revision())).unwrap_or(0)
}

/// `CoreApi::bindings`. A damaged value of the user's is logged when the list is read from its start.
pub(crate) fn rows(kind: u8, from: u32, out: &mut [BindingRow]) -> Result<usize, Status> {
    if on_other_task() {
        return Err(E_CONTEXT);
    }
    Ok(with_sources(|sources| {
        let list = BindingList::over(sources, USER.get());
        // SAFETY: the UI task, where the settings are read.
        unsafe {
            list.rows(
                SourceKind(kind),
                from as usize,
                out,
                &mut |owner, scope, version| {
                    REAL_CORE.log(
                        dkrt_sdk::logk::BINDINGS_DAMAGED,
                        dkrt_sdk::logk::F_ERROR,
                        [
                            u32::from(owner.id()),
                            scope.code(),
                            u32::from(version),
                            0,
                            0,
                        ],
                    )
                },
            )
        }
    }))
}

/// Give `target` the keys `keys` in `scope` (`UserBindings::rebind`). The page's call, on the UI task.
pub(crate) fn rebind(
    target: TargetId,
    scope: Scope,
    keys: [u8; 4],
) -> Result<WrittenStores, SaveRefusal> {
    // SAFETY: the UI task, where the settings are written.
    with_sources(|sources| unsafe { USER.get().rebind(sources, target, scope, keys) })
}

/// Give `target` its module's keys again (`UserBindings::reset`).
pub(crate) fn reset_keys(target: TargetId) -> Result<WrittenStores, SaveRefusal> {
    // SAFETY: as `rebind`.
    with_sources(|sources| unsafe { USER.get().reset(sources, target) })
}

/// The stores that can take a change: the project's when one is current, the device's when the record has room at all. UI task only.
pub(crate) fn stores() -> WrittenStores {
    let mut stores = WrittenStores::NONE;
    // SAFETY: the UI task.
    unsafe {
        if settings_overlay::loaded() {
            stores = stores.and(WrittenStores::of(Scope::Project));
        }
        if settings().capacity().0 != 0 {
            stores = stores.and(WrittenStores::of(Scope::Device));
        }
    }
    stores
}

/// The values of the current project may be others: another project is current, or the project layer came or went.
pub(crate) fn project_changed() {
    USER.get().project_changed()
}

/// `CoreApi::actions`.
pub(crate) fn actions(from: u32, out: &mut [ActionRow]) -> Result<usize, Status> {
    let device = dkrt_abi::platform::DeviceProfile::by_id(REAL_CORE.device_id());
    read(|directory| directory.actions(device.as_ref(), from as usize, out))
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
mod testing;
#[cfg(test)]
mod tests;
