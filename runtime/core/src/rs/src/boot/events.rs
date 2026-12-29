//! What the package reports to the boot record as it loads, takes down and reloads modules: the log events, the counters and the rows of the modules' entries. The rows of the
//! boot's own load loop are the package's (`BootRows`) until the entries exist.

use super::{heads, info, view};
use crate::dlog;
use crate::module_entries::ModuleEntries;
use crate::platform::st;
use dkrt_abi::boot_path::{path_hash, pick_index};
use dkrt_abi::module::{shown_name, LOG_NAME};
use dkrt_abi::state::{leaf_of, path_leaf};
use dkrt_sdk::*;

/// `pick_index` over this boot's record for the file at `path`: the hash of each index's full selection path at the boot is in its entry's row (a live load never writes it,
/// so an index stays the index its path had at the boot, whichever module used it in between).
pub unsafe fn live_index(path: *const u8, live: &[bool; BOOT_ROWS]) -> Result<usize, i32> {
    let mut hashes = [0u32; BOOT_ROWS];
    let mut k = 0;
    while k < BOOT_ROWS {
        if let Some(e) = ModuleEntries::get(k) {
            hashes[k] = e.row().boot_path();
        }
        k += 1;
    }
    pick_index(path_hash(path), &hashes, info().count as usize, live)
}

/// A live job starts to load index `k` (a load into a free index, or the load half of a reload): the loaded count drops if the module there is ACTIVE, and its row starts
/// again at INIT. An index with no entry has no row to restart: the new module's entry starts at INIT when it is placed.
pub unsafe fn begin_live(k: usize) {
    let b = info();
    if let Some(e) = ModuleEntries::get(k) {
        if e.row().state() == STATE_ACTIVE && b.loaded > 0 {
            b.loaded -= 1;
        }
        e.row_mut().restart();
    }
}

/// The log flags of a `MOD_LOAD` event with result `res`: an error flag only for a failure. `OK` and `LOADING` (the DSP part goes live later) are not failures, for a
/// content module and for a service provider alike.
pub(crate) fn load_flags(res: i32) -> u16 {
    if res == OK || res == LOADING {
        dlog::INFO
    } else {
        logk::F_ERROR
    }
}

/// The result `res` of the load of selection entry `k` (the file at `path`): the counters and the log events. The module's row is its owner's: the boot loop's, or
/// `account_load`.
pub unsafe fn report_module(
    k: usize,
    path: *const u8,
    res: i32,
    missing: &[u8; NEEDS_LEN],
    name: &[u8; LOG_NAME],
) {
    let b = info();
    st().last_result = res;
    if res == OK {
        b.loaded += 1;
    }
    let bad = load_flags(res);
    let shown = shown_name(path_leaf(path), name);
    let w = LOG_NAME;
    dlog::ev(
        logk::MOD_LOAD,
        bad,
        [
            k as u32,
            res as u32,
            dlog::word_of(shown.as_ptr(), 0, w),
            dlog::word_of(shown.as_ptr(), 4, w),
            dlog::word_of(shown.as_ptr(), 8, w),
        ],
    );
    if res == E_IMPORT && missing[0] != 0 {
        let m = *missing;
        dlog::ev(
            logk::MOD_NEEDS,
            logk::F_ERROR,
            [
                k as u32,
                dlog::word_of(m.as_ptr(), 0, NEEDS_LEN),
                dlog::word_of(m.as_ptr(), 4, NEEDS_LEN),
                dlog::word_of(m.as_ptr(), 8, NEEDS_LEN),
                0,
            ],
        );
    }
}

/// The boot record's account of a finished live load of selection index `k` (`Ops::load`): the row of the entry the load left there (a placed module's, or the record of a
/// module that was torn down) gets the end state, the load status, the missing module of an import error and the file name; an index that got an entry joins the count. An
/// index with none (the load never placed anything) is left as it was.
pub(crate) unsafe fn account_load(
    k: usize,
    path: *const u8,
    r: i32,
    missing: [u8; NEEDS_LEN],
    name: &[u8; LOG_NAME],
) {
    if let Some(e) = ModuleEntries::get(k) {
        let row = e.row_mut();
        row.loaded(r, &missing);
        row.set_name(path_leaf(path));
        let b = info();
        if k >= b.count as usize {
            b.count = k as u32 + 1;
        }
    }
    let missing = if r == E_IMPORT {
        missing
    } else {
        [0u8; NEEDS_LEN]
    };
    report_module(k, path, r, &missing, name);
}

/// The result `res` of the load of the provider file at the store path `path` (`services/<name>.dks`) that provides the service `hash`, loaded at `base` (0 when
/// it did not load): log only. The event is `MOD_LOAD` with the provider index (`dkrt_abi::module::PROVIDER_IDX`, not a selection index), the result, the first four
/// characters of the file name, the service hash and the base; the boot record and `LOADS` do not change.
pub unsafe fn report_provider(path: &[u8], res: i32, hash: u32, base: u32) {
    let leaf = leaf_of(path);
    let mut name = [0u8; 4];
    let mut j = 0;
    while j < 4 && j < leaf.len() {
        name[j] = leaf[j];
        j += 1;
    }
    let bad = load_flags(res);
    dlog::ev(
        logk::MOD_LOAD,
        bad,
        [
            dkrt_abi::module::PROVIDER_IDX,
            res as u32,
            dlog::word_of(name.as_ptr(), 0, 4),
            hash,
            base,
        ],
    );
}

/// The DSP part of the module loaded for selection index `idx` is over with result `r` (called by the DSP loader).
pub unsafe extern "C" fn report_dsp(idx: u32, r: i32) {
    dlog::ev(
        logk::MOD_DSP,
        if r == OK { dlog::INFO } else { logk::F_ERROR },
        [idx, r as u32, 0, 0, 0],
    );
    // only a module that waits for its DSP part takes the result; an active or failed module keeps its record
    if let Some(e) = ModuleEntries::get(idx as usize) {
        if e.row_mut().dsp_done(r) {
            e.row_mut().set_result(r);
            if r == OK {
                info().loaded += 1;
            }
        }
    }
}

/// Module `idx` of the selection was taken down because a service it needs failed (late teardown of a service whose DSP part failed): FAILED with `code`
/// (`E_MISSING`), the count of loaded modules corrected, one `MOD_DSP` event like the end of a DSP part.
pub unsafe extern "C" fn report_taken_down(idx: u32, code: i32) {
    if let Some(e) = ModuleEntries::get(idx as usize) {
        let was_active = e.row().state() == STATE_ACTIVE;
        if e.row_mut().taken_down() {
            let b = info();
            if was_active && b.loaded > 0 {
                b.loaded -= 1;
            }
            e.row_mut().set_result(code);
        }
    }
    dlog::ev(logk::MOD_DSP, logk::F_ERROR, [idx, code as u32, 0, 0, 0]);
}

/// `dkrt_boot_info`: this boot, as the C view with the rows.
pub unsafe fn boot_info(out: *mut DkrtBootInfo) {
    let b = info();
    let heads = heads();
    let v = view(&heads);
    let o = &mut *out;
    *o = DkrtBootInfo {
        magic: b.magic,
        version: 1,
        safe: b.safe,
        reason: b.reason,
        counter: b.counter,
        seq: b.seq,
        copy: b.copy,
        count: b.count,
        loaded: b.loaded,
        ui_reached: b.ui_reached,
        results: [0; BOOT_ROWS],
        core_cause: b.core_cause,
        stable: b.stable,
        needs: [[0; NEEDS_LEN]; BOOT_ROWS],
        states: [STATE_SELECTED; BOOT_ROWS],
        detail: [[0; 2]; BOOT_ROWS],
        unloads: b.unloads,
        reloads: b.reloads,
        memory_damaged: b.memory_damaged,
        package_block_bytes: b.package_block_bytes,
        memory_on_heap: b.memory_on_heap,
        heap_total: b.heap_total,
        heap_free: b.heap_free,
        heap_largest: b.heap_largest,
    };
    let mut k = 0;
    while k < BOOT_ROWS {
        let row = v.row(k);
        o.results[k] = row.result();
        o.needs[k] = *row.needs();
        o.states[k] = row.state();
        o.detail[k] = row.detail();
        k += 1;
    }
}

#[cfg(test)]
mod tests;
