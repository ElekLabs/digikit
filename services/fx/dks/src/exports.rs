//! The builder calls of the fx service as exports of the service file (`wrapper = "builder"` in sdk/sdk.toml): a module's `init` calls them, the loader links them to these entries,
//! and the state they fill is the owner's (`Builder`, reached through the file's cell). The calls that `patchkit gen` would write as thin wrappers cannot reach the owner, so these are
//! written by hand (`gen_exports.rs` checks their types). With no owner (before `init` made it or after `fini`) a call that opens a handle returns null, and the setters do nothing: a call outside the service's life
//! is as one outside `init`.
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_rt::ImportCore;

/// `dk_fx_add`: an export of the service file.
///
/// # Safety
///
/// The caller is a module's `init` (the loader links the call), so the service's owner and the core are alive for the call.
/// `ctx` is the handle the loader gave that `init`; `name` and `short_name` point to NUL-terminated texts that outlive the call.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_add(
    ctx: *mut u8,
    index: u32,
    name: *const u8,
    short_name: *const u8,
) -> *mut u8 {
    crate::DK_SVC_OWNER
        .with(|fx| {
            fx.builder()
                .add_fx(&ImportCore, ctx, index, name, short_name)
        })
        .unwrap_or(core::ptr::null_mut())
}

/// `dk_fx_add_page`: an export of the service file.
///
/// # Safety
///
/// The caller is a module's `init` (the loader links the call), so the service's owner and the core are alive for the call.
/// `fx` is a handle `dk_fx_add` returned; `name` and `short_name` point to NUL-terminated texts.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_add_page(
    fx: *mut u8,
    name: *const u8,
    short_name: *const u8,
) -> *mut u8 {
    crate::DK_SVC_OWNER
        .with(|owner| {
            owner
                .builder()
                .fx_add_page(&ImportCore, fx, name, short_name)
        })
        .unwrap_or(core::ptr::null_mut())
}

/// `dk_fx_page_add_param`: an export of the service file.
///
/// # Safety
///
/// The caller is a module's `init` (the loader links the call), so the service's owner and the core are alive for the call.
/// `p` is a handle `dk_fx_add_page` returned; `name` and `short_name` point to NUL-terminated texts.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_page_add_param(
    p: *mut u8,
    name: *const u8,
    short_name: *const u8,
    kind: u32,
    min: f32,
    max: f32,
    def: f32,
) -> *mut u8 {
    crate::DK_SVC_OWNER
        .with(|owner| {
            owner
                .builder()
                .page_add_fx_param(&ImportCore, p, name, short_name, kind, min, max, def)
        })
        .unwrap_or(core::ptr::null_mut())
}

/// `dk_fx_param_set_glyph`: an export of the service file.
///
/// # Safety
///
/// The caller is a module's `init` (the loader links the call), so the service's owner and the core are alive for the call.
/// `prm` is a handle `dk_fx_page_add_param` returned; `glyph` is the address of a glyph the module keeps, as the call states it.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_param_set_glyph(prm: *mut u8, glyph: *const u8) {
    crate::DK_SVC_OWNER.with(|owner| {
        owner
            .builder()
            .param_glyph(&ImportCore, prm, DevAddr::of_abi_addr(glyph).get())
    });
}

/// `dk_fx_set_routes`: an export of the service file.
///
/// # Safety
///
/// The caller is a module's `init` (the loader links the call), so the service's owner and the core are alive for the call.
/// `fx` is a handle `dk_fx_add` returned.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_set_routes(fx: *mut u8, allowed: u32, def: u32) {
    crate::DK_SVC_OWNER.with(|owner| owner.builder().fx_routes(&ImportCore, fx, allowed, def));
}

/// `dk_fx_set_mix`: an export of the service file.
///
/// # Safety
///
/// The caller is a module's `init` (the loader links the call), so the service's owner and the core are alive for the call.
/// `fx` is a handle `dk_fx_add` returned.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_set_mix(fx: *mut u8, def: u32) {
    crate::DK_SVC_OWNER.with(|owner| owner.builder().fx_mix(&ImportCore, fx, def));
}
