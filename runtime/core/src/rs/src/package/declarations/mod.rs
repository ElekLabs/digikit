//! What the loaded modules declare with tables (docs/design/parameter-table.md): the system package reads and checks a module's tables once, at its load and before `init`, and a
//! service gets finished entries through `CoreApi` (`declared_machine` and its siblings, the types of `dkrt_abi::declared`), and their counts with the module's commit.
//!
//! This folder is the whole of it, behind the functions below: nothing else in the package reaches in, and it reaches for nothing of the package but the core's log and task
//! check, so that it can move into a part that loads on demand. The loader calls `admit` (after placement, before `init`: a refusal is the load's `E_FORMAT`), `would_admit`
//! (a reload's check before the old module goes), `withdraw` (the load failed or the module is gone) and `counts`; the core's calls read `machine`, `effect`, `parameter` and
//! `page`.
//!
//! - `declarations`: [`Declarations`], the view of each module record.
//! - The view itself, what it checks and the decode of an entry are `module_tables::ModuleDeclaration`, which the tests of the services use too.
//!
//! It is not the directory of actions and bindings (`bindings`): that is what the live modules offer, in load order under a revision, read at any time after a module is
//! published. A declaration is read by the services while its module loads, before it is published, and has no order and no revision.
//!
//! The declarations are the UI task's alone, as the directory is: the loader writes them there and a service reads them there.

mod declarations;

use crate::package::resident::state::on_other_task;
use crate::package::unplaced::Unplaced;
use core::cell::RefCell;
use core::ptr::NonNull;
use declarations::Declarations;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{
    DeclaredCounts, DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter,
};
use dkrt_abi::image::{BaseRelocations, Head};
use dkrt_abi::ui_task::UiTask;
use dkrt_sdk::{E_CONTEXT, E_FORMAT, E_NOT_FOUND, OK};
use module_tables::{LoadedModule, ModuleDeclaration, Reason, Refusal};

/// All zero is empty, so it is `.bss`.
static DECLARATIONS: UiTask<RefCell<Declarations>> = UiTask::new(RefCell::new(Declarations::new()));

/// Read and check the tables of the module in record `rec`, whose image is the `len` bytes at `image`, placed at `base`, with the `EXPORTS` items `exports` of its header
/// table, and hold the view of them. A module without tables holds nothing. A refusal is logged once and returned.
///
/// # Safety
/// The image stays readable until `withdraw(rec)`.
pub(crate) unsafe fn admit<C: CoreApi>(
    core: &C,
    rec: usize,
    image: NonNull<u8>,
    base: u32,
    len: u32,
    exports: &[u8],
) -> Result<(), i32> {
    let read = ModuleDeclaration::read(LoadedModule::placed(image, base, len), exports);
    let held = read.map(|declaration| DECLARATIONS.get().borrow_mut().hold(rec, declaration));
    logged(core, rec, held)
}

/// Would `admit` take the tables of a file about to replace the module in record `rec`? Judged over the file's unplaced image; nothing is held or changed.
///
/// # Safety
/// `head` and `sections` of `dkrt_abi::image` accepted the file at `file`, which stays readable for the call.
pub(crate) unsafe fn would_admit<C: CoreApi>(
    core: &C,
    rec: usize,
    file: *const u8,
    head: &Head,
    exports: &[u8],
) -> Result<(), i32> {
    let image = NonNull::new_unchecked(file.add(head.image_off as usize) as *mut u8);
    let memory = LoadedModule::staged(
        image,
        head.image_size,
        head.image_size + head.bss,
        Unplaced::new(BaseRelocations::of(file, head)),
    );
    let judged = ModuleDeclaration::read(memory, exports).map(|_| ());
    logged(core, rec, judged)
}

/// `result`, with its refusal logged for the module in record `rec` and made the load's status.
fn logged<C: CoreApi>(core: &C, rec: usize, result: Result<(), Refusal>) -> Result<(), i32> {
    result.map_err(|refusal| {
        let [table, entry, reason] = refusal.log_args();
        // SAFETY: a log record of plain words.
        unsafe {
            core.log(
                dkrt_sdk::logk::DECLARATION_REFUSED,
                dkrt_sdk::logk::F_ERROR,
                [rec as u32 + 1, table, entry, reason, 0],
            )
        };
        E_FORMAT
    })
}

/// The module in record `rec` failed to load or is gone.
pub(crate) fn withdraw(rec: usize) {
    DECLARATIONS.get().borrow_mut().withdraw(rec)
}

/// Test only: nothing held, as when no record is in use.
#[cfg(test)]
pub(crate) fn reset() {
    *DECLARATIONS.get().borrow_mut() = Declarations::new()
}

/// What the commit of the module in record `rec` is told; all 0 for a module without tables.
pub(crate) fn counts(rec: usize) -> DeclaredCounts {
    let held = DECLARATIONS.get().borrow();
    held.of(rec)
        .map_or_else(DeclaredCounts::default, ModuleDeclaration::counts)
}

/// One entry of the module `owner` (record index + 1), copied out by `read`.
fn entry(
    owner: u8,
    index: u32,
    count: impl FnOnce(DeclaredCounts) -> u16,
    read: impl FnOnce(&ModuleDeclaration<Unplaced>) -> Result<(), Reason>,
) -> i32 {
    if on_other_task() {
        return E_CONTEXT;
    }
    let held = DECLARATIONS.get().borrow();
    let found = usize::from(owner)
        .checked_sub(1)
        .and_then(|rec| held.of(rec))
        .filter(|d| index < u32::from(count(d.counts())));
    match found.map(read) {
        Some(Ok(())) => OK,
        // gone, never declared, or damaged by its module since the load
        _ => E_NOT_FOUND,
    }
}

pub(crate) fn machine(owner: u8, index: u32, out: &mut DeclaredMachine) -> i32 {
    entry(owner, index, |c| c.machines, |d| d.machine(index, out))
}

pub(crate) fn effect(owner: u8, index: u32, out: &mut DeclaredEffect) -> i32 {
    entry(owner, index, |c| c.effects, |d| d.effect(index, out))
}

pub(crate) fn parameter(owner: u8, index: u32, out: &mut DeclaredParameter) -> i32 {
    entry(owner, index, |c| c.parameters, |d| d.parameter(index, out))
}

pub(crate) fn page(owner: u8, index: u32, out: &mut DeclaredPage) -> i32 {
    entry(owner, index, |c| c.pages, |d| d.page(index, out))
}

#[cfg(test)]
mod tests;
