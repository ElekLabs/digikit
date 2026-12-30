//! Boot-time loading (docs/plans/digikit-runtime.md decision 9, Phase 6; finding 37).
//!
//! `dkrt_boot` runs once per boot from the main-OS task, just before the MainScreenView constructor (`src/cf/tramp.s`
//! `dkrt_boot_hook`): the block read, the DSP and the block-frame interrupt work there and the machine view is not built yet.
//! It reads the selection record, decides about safe mode, raises the boot counter, and loads the selected modules in order
//! through the same loader as ever (a module that fails is skipped and reported; the others load). DSP code is sent with
//! `dl_send` and awaited by polling the state machine here (bounded); what has not finished when the bound is reached continues
//! in the UI-loop hook as before. The boot counter is cleared by `ui_pass` once the session has been stable: `STABLE_BLOCKS` DSP blocks (30 s)
//! after the first UI-loop pass, in a safe boot too. A boot that dies before then counts as bad. The level of the boot (normal, safe or core-only) is
//! `level::decide`'s; a boot the counter caused counts itself, a key or flag safe boot does not, and a core-only boot that crashes caused never clears the
//! counter (the package file written, or RETRY, does).
//!
//! The record is the only thing the runtime writes to the card here, and only to its two sectors (`store::Layout::sel_a`/`sel_b`), through
//! `block_write`, which refuses a write when the card's area is not ours (`card.rs`): then the boot counter is not raised either.

use crate::boot_env::{BootEnv, RealBootEnv};
use crate::level::{decide, CoreOnlyReason, Inputs, Level, PackageStatus, SafeReason};
use crate::module_entries::ModuleEntries;
use crate::safe_mode::{key_held_with, DKRT_STABLE_BLOCKS, KEEP_COUNTER, LATE_FLOOR};
use crate::selection::{
    current_with, update_with, BootSelection, Choice, REC, REC_COPY, REC_VALID,
};
use crate::{card, dlog, fault};
use core::ptr::{addr_of, addr_of_mut};
use dkrt_abi::resident::BootSummary;
use dkrt_abi::state::{leaf_of, BootRow, LoadsView};
use dkrt_sdk::sel::{self, Record};
use dkrt_sdk::*;

pub(crate) const INFO_MAGIC: u32 = BootSummary::MAGIC;

// every path of a saved selection has a row of the boot
const _: () = assert!(SEL_CEIL <= BOOT_ROWS);

/// The boot record (version 2): the scalars. A module's row is in its entry (`ModuleEntries`); `loads_view` and `boot_info` put the rows together.
#[no_mangle]
pub static mut DKRT_BOOT: BootSummary = BootSummary::zero();

/// The file name of each module of this boot's selection (the part of its path after the last `/`, up to `NAME_LEN - 1` bytes, NUL padded): the LOADS
/// command reports it with the result, and the record may change after the boot (a SELECT).
pub use dkrt_abi::state::NAME_LEN;

/// The file name of each path of the selection record's head (NUL padded): the name of a row that has no entry (a row past them has none).
unsafe fn heads() -> [[u8; NAME_LEN]; SEL_V1_PATHS] {
    let mut out = [[0u8; NAME_LEN]; SEL_V1_PATHS];
    let rec = &*addr_of!(REC);
    let mut k = 0;
    while k < rec.paths.len() {
        let mut row = BootRow::SELECTED;
        row.set_name(leaf_of(&rec.paths[k]));
        out[k] = *row.name();
        k += 1;
    }
    out
}

/// `LoadsView` over the modules' entries: the rows `LOADS` and `dkrt_boot_info` report. `heads` is `heads()`.
unsafe fn view<'a>(heads: &'a [[u8; NAME_LEN]; SEL_V1_PATHS]) -> LoadsView<'a> {
    let b = info();
    let mut rows: [Option<&'a BootRow>; BOOT_ROWS] = [None; BOOT_ROWS];
    let mut k = 0;
    while k < BOOT_ROWS {
        rows[k] = ModuleEntries::get(k).map(|e| &*(e.row() as *const BootRow));
        k += 1;
    }
    LoadsView {
        count: b.count as usize,
        safe: b.safe != 0,
        settled: b.settled != 0,
        rows,
        heads,
    }
}

/// The `LOADS` reply body (version 2) into `out` (`dkrt_abi::state::loads_len(SEL_V1_PATHS)` bytes): the first `SEL_V1_PATHS` modules, the bytes written.
pub unsafe fn loads_reply(out: &mut [u8]) -> usize {
    let heads = heads();
    dkrt_abi::state::loads_v2(&view(&heads), out)
}

/// The `LOADS` reply body (version 3) from module `start` into `out`: the page of as many modules as fit, the bytes written.
pub unsafe fn loads_page(start: usize, out: &mut [u8]) -> usize {
    let heads = heads();
    dkrt_abi::state::loads_v3(&view(&heads), start, out)
}

/// The load status of each index of the selection (`LoadsView`'s rows).
pub unsafe fn results() -> [i32; BOOT_ROWS] {
    let heads = heads();
    let v = view(&heads);
    let mut out = [OK; BOOT_ROWS];
    let mut k = 0;
    while k < BOOT_ROWS {
        out[k] = v.row(k).result();
        k += 1;
    }
    out
}

/// Test only: the C view of this boot with the rows of the entries (`dkrt_boot_info`), for a test that reads a module's result, state, detail or missing need.
#[cfg(test)]
pub(crate) unsafe fn rows() -> DkrtBootInfo {
    let mut out: DkrtBootInfo = core::mem::zeroed();
    events::boot_info(&mut out);
    // the rows of every entry, whatever count the test gave the boot
    let heads = heads();
    let mut v = view(&heads);
    v.count = BOOT_ROWS;
    for k in 0..BOOT_ROWS {
        let row = v.row(k);
        out.results[k] = row.result();
        out.needs[k] = *row.needs();
        out.states[k] = row.state();
        out.detail[k] = row.detail();
    }
    out
}

/// Test only: the file name of index `k` as `LOADS` shows it.
#[cfg(test)]
pub(crate) unsafe fn boot_name(k: usize) -> [u8; NAME_LEN] {
    let heads = heads();
    *view(&heads).row(k).name()
}

/// `dkrt_boot_name`: copy the name of index `k` to `out` (`NAME_LEN` bytes); `E_NOT_FOUND` past `BOOT_ROWS`.
pub unsafe fn name_copy(k: usize, out: *mut u8) -> i32 {
    if k >= BOOT_ROWS {
        return dkrt_sdk::E_NOT_FOUND;
    }
    let heads = heads();
    let row = view(&heads).row(k);
    let mut i = 0;
    while i < NAME_LEN {
        *out.add(i) = row.name()[i];
        i += 1;
    }
    dkrt_sdk::OK
}

/// Paths of the selection this boot loaded (for CAPACITY).
pub fn selected() -> u32 {
    info().count
}

pub fn info() -> &'static mut BootSummary {
    unsafe { &mut *addr_of_mut!(DKRT_BOOT) }
}

/// The boot hook (once per boot, main-OS task).
#[no_mangle]
pub unsafe extern "C" fn dkrt_boot() {
    crate::state::init_once();
    // the boot hook runs in the main-OS task, which is the UI task: what only that task may touch is guarded from here on
    crate::resident_query::note_ui_task();
    enter(crate::dev::valid(), &RealBootEnv::new());
}

/// `dkrt_boot` over a device validity and a boot env. An invalid device object (a patch bug, no firmware to read) takes no boot at all: no module loads, nothing is written, and no
/// package is attached (the attach belongs to `run`, once the level is known), so every hook answers with the core's default and the firmware stays stock.
///
/// The arena is no longer set up in `state::init_once`: the claim of the runtime's memory (`BootEnv::claim_memory`) and `arena::init` over it run in `run`, so the arena
/// exists only in a boot that `run`s. An unpatched or invalid device returns here first, claims nothing and leaves the arena empty (`arena::bounds` 0, `alloc` finds
/// nothing, `RuntimeMemory` has no blocks): no module loads in such a boot, so nothing asks it for memory.
pub(crate) unsafe fn enter<E: BootEnv>(device_valid: bool, env: &E) {
    if !device_valid {
        return;
    }
    if info().magic == INFO_MAGIC {
        return; // the constructor ran once already: a second call is a bug, not a second boot
    }
    run(env);
    env.scrub_heap();
}

/// The boot over `env` (`dkrt_boot` with the device's, the host tests with a fake card): the selection record, the safe-mode decision, the boot counter, the tables of the
/// selection, the providers and the package manager's load. The firmware's own parts (the settings, the crash record's RAM, the intro screen) are `BootEnv` steps.
fn is_core_only(level: Level) -> bool {
    // if chain, no `match` (see `level::SafeReason`)
    if let Level::CoreOnly(_) = level {
        true
    } else {
        false
    }
}

pub(crate) unsafe fn run<E: BootEnv>(env: &E) {
    let b = info();
    b.magic = INFO_MAGIC;
    b.version = 2;
    let (rec, copy, unreadable) = match current_with(env.platform()) {
        Choice::Use { record, copy, .. } => (Some(record), copy, false),
        Choice::Empty => (None, 0, false),
        Choice::Unreadable => (None, 0, true),
    };
    let valid = rec.is_some();
    let mut r = rec.unwrap_or(Record::empty());
    // the runtime's own memory, before stage 1 needs the package block. A refusal is reported and leaves the blocks empty: the boot runs core-only with its own cause (`CoreOnlyReason::MemoryUnavailable`), not a damaged package
    let memory = env.claim_memory();
    if let Err(refusal) = memory {
        refusal.report();
    }
    dlog::ev(
        logk::BOOT_START,
        dlog::INFO,
        [
            RUNTIME_VERSION,
            crate::platform::device(),
            r.stable_blocks,
            r.seq,
            r.boot_counter,
        ],
    );
    // the card's area: ours, blank or neither (read-only), before anything is written
    card::check_with(env.platform());
    // the settings record (the fx routes and send amounts): into RAM before the UI starts
    env.settings_load();
    // the restart the record marks, settled; the mark goes out of `r`; the counter write below or the one `Settled::finish` makes puts that on the card, and only then is the outcome logged
    let settled = env.settle_restart(&mut r);
    // the crash record and the RAM probe of the boot before
    env.keep_probe();
    if env.crash_at_boot() {
        let seen = fault::seen();
        if seen.found != 0 && seen.stable != 0 {
            // the crashed boot had already cleared its counter: count it as bad now, and keep that one count until a boot with no crash
            // behind it has run 30 s (`ui_pass`)
            LATE_FLOOR = crate::safe_mode::count_late_crash(&mut r);
        }
    }
    b.seq = if valid { r.seq } else { 0 };
    b.copy = copy;
    b.counter = r.boot_counter;
    b.count = r.count;
    REC = r;
    REC_VALID = valid;
    REC_COPY = copy;
    if r.stable_blocks != 0 {
        DKRT_STABLE_BLOCKS.0 = r.stable_blocks;
    }
    // the level of this boot (`level::decide`): the record cannot be read, or it asked for safe mode, or the key, or a DSP hang or panic record, or too many boots
    // that did not reach the stable period; and the state of the system package, which can make the boot core-only
    let mut level = decide(&Inputs {
        record_unreadable: unreadable,
        safe_once: r.flags & sel::FLAG_SAFE_ONCE != 0,
        safe_key_held: key_held_with(env.platform()),
        // a stop of the DSP or a panic in the boot before: one is enough, even after a stable boot; the selection stays as it is
        dsp_hang_seen: fault::seen().hang != 0,
        panic_seen: fault::seen().panic != 0,
        boot_counter: r.boot_counter,
        // no block, no package: the status stage 1 gives a package that has no room
        package: if memory.is_ok() {
            env.load_package()
        } else {
            PackageStatus::MemoryRefused
        },
    });
    dlog::ev(
        logk::BOOT_RECORD,
        dlog::INFO,
        [r.seq, copy, r.boot_counter, r.count, r.flags],
    );
    // a boot that the counter or crashes caused counts itself, and the one-shot flag is consumed, before any package code runs: a fault or a hang in the package's
    // entry then counts toward safe mode and core-only (`Level::counts_boot`); no core-only boot clears the counter, only a system.dksp write or RETRY
    let mut flag_written = false;
    if level == Level::Safe(SafeReason::Flag)
        || (is_core_only(level) && r.flags & sel::FLAG_SAFE_ONCE != 0)
    {
        // honoured once, or overruled by core-only (which comes first): clear the flag, so that RETRY or a new package is not followed by a surprise safe boot
        // (the counter is left as it is: no core-only boot clears it)
        r.flags &= !sel::FLAG_SAFE_ONCE;
        flag_written = update_with(env.platform(), r, copy, valid) == OK;
    }
    let mut counted =
        crate::safe_mode::count_boot_with(env.platform(), level, r, copy, valid, card::writable());
    if let Some(s) = settled {
        // the writes above carry the cleared mark (`r`); a boot that made none writes it itself, and the outcome is logged after
        let counted_write = card::writable() && level.counts_boot();
        s.finish(
            env.platform(),
            r,
            copy,
            valid,
            flag_written || counted_write,
        );
    }
    // the package gets the resident table and gives its hooks (declare-check-commit of its services); a core-only boot runs none of its code. The host directory is empty and
    // not ready until the core has filled its own entries (the block the package is placed in, before the package starts) and the package has filled its own at its entry; the
    // core marks it ready last, so a tool that reads it during the start sees no package, never a half-filled table.
    crate::host_dir::clear();
    if is_core_only(level) {
        // stage 1 may have placed the package (core-only by crashes): give its block back
        env.abandon_package();
    } else {
        let started = if let Some((lo, hi)) = env.package_extent() {
            crate::host_dir::publish_core(lo, hi);
            env.start_package()
        } else {
            // a package without a placed block cannot be told apart from none: it does not run
            false
        };
        if started {
            crate::host_dir::complete();
        } else {
            // the package was placed and its table accepted, yet it gave no hooks (or there is no block to audit): it cannot run on this core. The boot stays counted: the package's
            // entry ran, and a fault in it would have counted. Like every core-only boot, its stable period does not clear the count: repeated start failures climb to CORE_ONLY_AFTER
            env.abandon_package();
            crate::host_dir::clear();
            level = Level::CoreOnly(CoreOnlyReason::PackageIncompatible);
            // core-only comes first: it consumes the one-shot flag too (the record as counted above, so the count stays)
            if counted.flags & sel::FLAG_SAFE_ONCE != 0 {
                counted.flags &= !sel::FLAG_SAFE_ONCE;
                update_with(env.platform(), counted, copy, valid);
            }
        }
    }
    KEEP_COUNTER = level.keeps_counter();
    let core_only = is_core_only(level);
    if level != Level::Normal {
        // if chains, not a `match` (a jump table is not ColdFire code)
        let reason = if let Level::Safe(why) = level {
            why.code()
        } else if core_only {
            SAFE_CORE_ONLY
        } else {
            SAFE_NONE
        };
        let core_only_code = if let Level::CoreOnly(why) = level {
            why.code()
        } else {
            CORE_NONE
        };
        // a boot that loads no module (safe or core-only) reports `safe` to the hosts; the core-only reason is the SAFE event's argument 3
        b.safe = 1;
        b.reason = reason;
        b.core_cause = core_only_code;
        LATE_FLOOR = 0;
        dlog::ev(
            logk::SAFE,
            logk::F_ERROR,
            [reason, r.boot_counter, r.seq, core_only_code, 0],
        );
        // a safe or core-only boot loads no module: show its screen in place of the stock intro (no storage access, built here on the main-OS task)
        if let Level::CoreOnly(why) = level {
            crate::intro::show_core_only(why);
        } else {
            crate::intro::show_safe(reason);
        }
        // no provider loads and the installer writes nothing: every hook site stays stock
        if !core_only {
            // (a core-only boot has no package: nothing to tell, and every hook answers with the resident core's defaults)
            env.set_safe();
        }
        // no module has an entry: `LoadsView` shows each selected index SKIPPED
        return;
    }
    // raise the counter before anything of a module runs; the stable period clears it. This counts from the first boot: with no record
    // yet (a fresh flash) the write creates one. On a card the runtime does not write there is no counter, so no safe mode by counter
    // (ABOUT says so).
    r = counted;
    // The frames that carry DSP code do not flow yet (they start with the sound engine, later in the task), so a module's CF part
    // goes live now and its DSP part follows over the UI-loop passes (`LOADING` in the report until then).
    // a selection longer than the record holds has its rest in a tail file: read it for the length of the load, so that what this boot cannot load is logged
    let selection = BootSelection::load(&r);
    // the modules this boot loads: every path of the selection (the head record's and the tail's), up to the rows of the boot info
    let paths = selection.paths();
    b.count = paths.count() as u32;
    // the header table of every file of the selection, before the first load (reads the files; the staging buffer is free): the plan reads them
    env.read_tables(&r, &paths);
    // the providers for the hard needs the runtime does not meet, searched on the card from the header tables that read gave
    env.find_providers(paths.count());
    // the package manager orders the selection and the services it needs by the package graph, refuses what the graph or the rules of the core refuse, loads the rest (services
    // first), reports each module in selection order and the providers in the log
    env.load(&r, &paths);
    selection.log(paths.count());
    selection.release();
    // the load loop is over: an index of the selection with no entry by now did not get one (`LoadsView`)
    b.settled = 1;
    // module code has run: the guards of the arena and the package block
    crate::memory::audit();
    // the firmware heap's first sample: the capacity report shows it, and a corrupt heap is latched from here on
    crate::health::sample_heap_at_boot();
    // core/introblank: no module took the intro, so the black intro has nothing to wait for
    crate::intro::end_blank();
}

mod events;
pub use events::*;
