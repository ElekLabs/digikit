//! `dk_shortcuts_mode_begin` and `dk_shortcuts_mode_end`. They write the `KeyMode` alone and not the owner, so a module calls them also from an action or a mode key that
//! the service itself fired.
use super::on_ui_task;
use crate::chords::{KeyMode, ModeKey, MODE_KEYS};
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_abi::provider::Status;
use dkrt_abi::shared::Shared;
use dkrt_sdk::{E_CONTRACT, E_RANGE};

/// `dk_mode_key` of `<dk/platform/shortcuts.h>`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModeKeyDecl {
    pub size: u32,
    pub key: u32,
    pub on: Option<ModuleFn>,
    pub off: Option<ModuleFn>,
}

/// Begin the mode of the calling module with the `count` keys at `keys`, each call given `arg`. The table is copied. The refusals of `KeyMode::begin`, and `E_RANGE` for a
/// null table, `E_CONTRACT` for another `size`, `E_CONTEXT` for another task.
///
/// # Safety
/// `keys` is null or points at `count` entries whose functions are code of the calling module.
pub unsafe fn begin_mode<C: CoreApi>(
    core: &C,
    mode: &Shared<KeyMode>,
    keys: *const ModeKeyDecl,
    count: u32,
    arg: *mut u8,
) -> Result<(), Status> {
    on_ui_task(core)?;
    let count = count as usize;
    if keys.is_null() || count == 0 || count > MODE_KEYS {
        return Err(E_RANGE);
    }
    let mut table = [ModeKey::NONE; MODE_KEYS];
    for (i, to) in table.iter_mut().enumerate().take(count) {
        let decl = keys.add(i).read();
        if decl.size as usize != core::mem::size_of::<ModeKeyDecl>() {
            return Err(E_CONTRACT);
        }
        *to = ModeKey {
            key: decl.key,
            on: decl.on,
            off: decl.off,
        };
    }
    let owner = core.current_source();
    let generation = core.load_generation(owner);
    mode.with(core, |m| m.begin(owner, generation, arg, &table[..count]))
}

/// End the mode of the calling module. Nothing is done for another module, from another task or with no mode on.
pub fn end_mode<C: CoreApi>(core: &C, mode: &Shared<KeyMode>) {
    if on_ui_task(core).is_ok() {
        let owner = core.current_source();
        mode.with(core, |m| m.end(owner));
    }
}
