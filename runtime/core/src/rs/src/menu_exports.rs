//! The exports the DIGIKIT menu calls (`dkrt_scan`, `dkrt_fit`, `dkrt_capacity`, `dkrt_live` and their companions): the symbols stay in the resident core while the menu
//! is not part of the package, and each one calls the package through its hook (`hooks.rs`). With no package they answer with the defaults of the hook.

use crate::hooks;
use crate::state::init_once;
use dkrt_sdk::{DkrtFitOut, DkrtLive, DkrtPool, DkrtScan};

/// `dkrt_scan(out, max)`: the `.dkm` files of the store under `modules/` (docs in `abi.toml`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_scan(out: *mut DkrtScan, max: u32) -> i32 {
    init_once();
    hooks::scan(out, max)
}

/// `dkrt_scan_reads()`: the sector reads the last `dkrt_scan` made to read the needs.
#[no_mangle]
pub unsafe extern "C" fn dkrt_scan_reads() -> u32 {
    hooks::scan_reads()
}

/// `dkrt_fit(entries, n, ticked, out)`: which modules fit.
#[no_mangle]
pub unsafe extern "C" fn dkrt_fit(
    entries: *const DkrtScan,
    n: u32,
    ticked: *const u8,
    out: *mut DkrtFitOut,
) -> i32 {
    init_once();
    hooks::fit(entries, n, ticked, out)
}

/// `dkrt_capacity(out, start, max)`: the pools of the CAPACITY command from number `start`.
#[no_mangle]
pub unsafe extern "C" fn dkrt_capacity(out: *mut DkrtPool, start: u32, max: u32) -> u32 {
    init_once();
    hooks::capacity(out, start, max)
}

/// `dkrt_live(op, path)`: queue a live job from the menu.
#[no_mangle]
pub unsafe extern "C" fn dkrt_live(op: u32, path: *const u8) -> i32 {
    init_once();
    hooks::live(op, path)
}

/// `dkrt_live_state(out)`: the phase, result, step and teardown flag of the live job.
#[no_mangle]
pub unsafe extern "C" fn dkrt_live_state(out: *mut DkrtLive) {
    hooks::live_state(out)
}

/// `dkrt_record_name(owner, out)`: core/ui asks the package for the name of a record (`ui.record_name`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_record_name(owner: u32, out: *mut u8) -> i32 {
    hooks::ui_record_name(owner, out)
}

/// `dkrt_ui_settings_rows(settings_menu)`: the end of the SETTINGS rebuild (`core/ui`) asks the package for its rows (`ui.settings_rows`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_settings_rows(settings_menu: *mut u8) {
    hooks::ui_settings_rows(settings_menu)
}

/// `dkrt_ui_text_slot_bytes()`: the bytes core/ui gives a text page (`ui.text_page.slot_bytes`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_slot_bytes() -> u32 {
    hooks::ui_text_slot_bytes()
}

/// `dkrt_ui_text_init(slot)`: core/ui makes the scroll of a text page in the slot of its menu (`ui.text_page.init`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_init(slot: *mut u8) -> i32 {
    hooks::ui_text_init(slot)
}

/// `dkrt_ui_text_rows(slot, count, fit)`: the page is `count` rows and the screen holds `fit` (`ui.text_page.rows`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_rows(slot: *mut u8, count: u32, fit: u32) {
    hooks::ui_text_rows(slot, count, fit)
}

/// `dkrt_ui_text_to_top(slot)`: back to the first row (`ui.text_page.to_top`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_to_top(slot: *mut u8) {
    hooks::ui_text_to_top(slot)
}

/// `dkrt_ui_text_top(slot)`: the first row shown (`ui.text_page.top`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_top(slot: *const u8) -> u32 {
    hooks::ui_text_top(slot)
}

/// `dkrt_ui_text_key(slot, now, key, flags)`: a firmware key for the page (`ui.text_page.key`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_key(slot: *mut u8, now: u32, key: u32, flags: u32) -> u32 {
    hooks::ui_text_key(slot, now, key, flags)
}

/// `dkrt_ui_text_turn(slot, now, delta, coarse)`: a turn of the level encoder for the page (`ui.text_page.turn`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_ui_text_turn(
    slot: *mut u8,
    now: u32,
    delta: i32,
    coarse: u32,
) -> u32 {
    hooks::ui_text_turn(slot, now, delta, coarse)
}
