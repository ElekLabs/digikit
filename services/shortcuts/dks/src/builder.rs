//! The builder calls of the shortcuts service as exports of the service file (`wrapper = "builder"` in sdk/sdk.toml): a module's `init` opens the service and binds its actions, the
//! loader links the imports to these entries, and the state they fill is the owner's (`Builder::open`, `Builder::bind`, reached through the file's cell). The calls that
//! `patchkit gen` would write as thin wrappers cannot reach the owner, so these are written by hand. The owner has the typed verbs; the C ABI (raw pointers, `i32` codes) is here.
use dkrt_sdk::{api, E_BUSY};
use dkrt_svc_rt::dkrt_abi::core_api::ModuleFn;
use dkrt_svc_rt::ImportCore;

/// `dk_shortcuts_open(ctx, &sc)`: see `Builder::open`. No owner (before `init` made it or after `fini`) or a busy one: `E_BUSY`, the module may call again.
///
/// # Safety
/// `ctx` is the module context the loader passed to `init`, and `out` is a writable pointer (or null, refused).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_shortcuts_open(ctx: *mut u8, out: *mut *mut u8) -> i32 {
    crate::DK_SVC_OWNER
        .with(|shortcuts| shortcuts.builder().open(&ImportCore, ctx, out))
        .unwrap_or(E_BUSY)
}

/// `dk_shortcuts_bind(sc, def, on, off, arg)`: see `Builder::bind`.
///
/// # Safety
/// `sc` is a handle `dk_shortcuts_open` gave, and `def` points to a `dk_shortcut_def` (or is null, refused).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_shortcuts_bind(
    sc: *mut u8,
    def: *const u8,
    on: Option<ModuleFn>,
    off: Option<ModuleFn>,
    arg: *mut u8,
) -> i32 {
    crate::DK_SVC_OWNER
        .with(|shortcuts| shortcuts.builder().bind(&ImportCore, sc, def, on, off, arg))
        .unwrap_or(E_BUSY)
}

// the entries have the types sdk/sdk.toml gives the imports
const _: api::DkShortcutsOpenFn = dk_shortcuts_open;
const _: api::DkShortcutsBindFn = dk_shortcuts_bind;
