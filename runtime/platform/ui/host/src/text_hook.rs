//! The `dkrt_ui_text_*` calls of core/ui for the C harness: what the resident core's thunks do with the system package's `ui.text_page` hook (runtime/core/src/rs/src/hooks.rs), over the package's own
//! owner (`dkrt_menu_list::TextSlot`, the entries the package's hook table holds). A test takes the hook away with `dt_text_hook(0)`: the calls then answer as the core does with no package (the init is
//! refused with `E_NOT_FOUND`, the rest do nothing), and `dt_reset` puts it back.

use dkrt_menu_list::TextSlot;
use dkrt_sdk::{E_NOT_FOUND, UI_TEXT_UNHANDLED};
use std::sync::atomic::{AtomicBool, Ordering};

static HOOK: AtomicBool = AtomicBool::new(true);
static INIT_REFUSED: AtomicBool = AtomicBool::new(false);

fn present() -> bool {
    HOOK.load(Ordering::SeqCst)
}

/// Is the package's text page hook there (1) or gone (0)? The harness's `dt_reset` gives it back.
#[no_mangle]
pub extern "C" fn dt_text_hook(on: i32) {
    HOOK.store(on != 0, Ordering::SeqCst);
}

/// Does the package give its size but refuse the init of the slot (1)? `dt_reset` and a call with 0 put it back.
#[no_mangle]
pub extern "C" fn dt_text_init_refused(on: i32) {
    INIT_REFUSED.store(on != 0, Ordering::SeqCst);
}

#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_slot_bytes() -> u32 {
    if present() {
        TextSlot::BYTES as u32
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_init(slot: *mut u8) -> i32 {
    if present() && INIT_REFUSED.load(Ordering::SeqCst) {
        dkrt_sdk::E_NOMEM
    } else if present() {
        TextSlot::init(slot)
    } else {
        E_NOT_FOUND
    }
}

#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_rows(slot: *mut u8, count: u32, fit: u32) {
    if present() {
        TextSlot::rows(slot, count, fit)
    }
}

#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_to_top(slot: *mut u8) {
    if present() {
        TextSlot::to_top(slot)
    }
}

#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_top(slot: *const u8) -> u32 {
    if present() {
        TextSlot::top(slot)
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_key(slot: *mut u8, now: u32, key: u32, flags: u32) -> u32 {
    if present() {
        TextSlot::key(slot, now, key, flags)
    } else {
        UI_TEXT_UNHANDLED
    }
}

#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_turn(
    slot: *mut u8,
    now: u32,
    delta: i32,
    coarse: u32,
) -> u32 {
    if present() {
        TextSlot::turn(slot, now, delta, coarse)
    } else {
        UI_TEXT_UNHANDLED
    }
}
