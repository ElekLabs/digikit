//! The public C ABI of the runtime: load, poll functions, module and effect listings, the selection, boot info and restart.

use crate::hooks;
use crate::module_entries::ModuleEntries;
use crate::platform::st;
use crate::platform::PLATFORM;
use crate::state::{
    init_once, DKRT_POLLS, DKRT_POLL_OWNER, DKRT_UNLOAD_OBSERVERS, OBSERVERS, POLLS,
    POLL_OWNER_RUNTIME, REC_CEIL,
};
use crate::{boot, dlog, selection, settings};
use core::ptr::{addr_of, addr_of_mut, read_volatile};
use dkrt_abi::platform::Platform;
use dkrt_sdk::*;

// ---- the public C ABI ----------------------------------------------------------------------------------------------------

/// Load the module file `path` (NUL-terminated, relative to the store root, for example "modules/dyn-demo.dkm").
/// Returns 0 or a negative `E_*` code; on an error nothing was left behind. Task context only; not reentrant. Only the boot hook
/// loads: the module set is fixed per session, so every other caller gets `E_BOOT_ONLY` (hot reload and `dkrt_unload` are archived,
/// tag `digikit-hot-reload-v1`, docs/plans/digikit-hot-reload.md).
#[no_mangle]
pub unsafe extern "C" fn dkrt_load(path: *const u8) -> i32 {
    init_once();
    let r = hooks::module_load(path);
    st().last_result = r;
    r
}

/// Add a function that `dkrt_tick` calls once per UI-loop pass, in the UI task (`core/ui` keeps its `dk_ui_tick` timers with one). Adding one
/// that is in the table is OK; `E_NOMEM` when it is full. Task context.
#[no_mangle]
pub unsafe extern "C" fn dkrt_poll_add(f: usize) -> i32 {
    if f == 0 {
        return E_CONTRACT;
    }
    let t = &mut *addr_of_mut!(DKRT_POLLS);
    let mut free = POLLS;
    let mut i = 0;
    while i < POLLS {
        if t[i] == f {
            return OK;
        }
        if t[i] == 0 && free == POLLS {
            free = i;
        }
        i += 1;
    }
    if free == POLLS {
        return E_NOMEM;
    }
    t[free] = f;
    (*addr_of_mut!(DKRT_POLL_OWNER))[free] = poll_owner(f);
    OK
}

/// Add an unload observer (`dkrt_unload_observer_add`). Task context.
#[no_mangle]
pub unsafe extern "C" fn dkrt_unload_observer_add(f: usize) -> i32 {
    if f == 0 {
        return E_CONTRACT;
    }
    let t = &mut *addr_of_mut!(DKRT_UNLOAD_OBSERVERS);
    let mut free = OBSERVERS;
    let mut i = 0;
    while i < OBSERVERS {
        if t[i] == f {
            return OK;
        }
        if t[i] == 0 && free == OBSERVERS {
            free = i;
        }
        i += 1;
    }
    if free == OBSERVERS {
        return E_NOMEM;
    }
    t[free] = f;
    OK
}

/// Remove an unload observer (no effect when it is not there). Task context.
#[no_mangle]
pub unsafe extern "C" fn dkrt_unload_observer_remove(f: usize) {
    let t = &mut *addr_of_mut!(DKRT_UNLOAD_OBSERVERS);
    let mut i = 0;
    while i < OBSERVERS {
        if f != 0 && t[i] == f {
            t[i] = 0;
        }
        i += 1;
    }
}

/// The owner id of a module context: its record index; `E_CONTRACT` for a pointer that is not the live context of a loaded module or service file.
#[no_mangle]
pub unsafe extern "C" fn dkrt_ctx_owner(ctx: usize) -> i32 {
    hooks::ctx_owner(ctx)
}

/// core/ui is about to call code of the record `owner` (a view's draw, a timer, a dialog's `done`): that module is the running source in the callback phase. Returns what ran before, for `dkrt_owner_leave`.
#[no_mangle]
pub unsafe extern "C" fn dkrt_owner_enter(owner: u32) -> u32 {
    crate::module_call::enter_detached(owner as usize)
}

/// Gives back what `dkrt_owner_enter` returned.
#[no_mangle]
pub unsafe extern "C" fn dkrt_owner_leave(prev: u32) {
    crate::module_call::leave_detached(prev);
}

/// What the running module code is (`dlog::PHASE_*`); 0 outside module code. UI task.
#[no_mangle]
pub unsafe extern "C" fn dkrt_phase() -> u32 {
    crate::dlog::current_phase() as u32
}

/// Tell every observer that the record `owner` (a content module or a service file) is unloaded: after its `fini` and the drop of its polls, before its code is freed. An observer that lies in the unloaded
/// module `[base, base + size)` is dropped first (it would call into freed code).
pub(crate) unsafe fn notify_unload(owner: usize, base: u32, size: u32) {
    let t = &mut *addr_of_mut!(DKRT_UNLOAD_OBSERVERS);
    let mut i = 0;
    while i < OBSERVERS {
        if t[i] != 0 && in_range(t[i] as u32, base, size) {
            t[i] = 0;
        }
        i += 1;
    }
    i = 0;
    while i < OBSERVERS {
        let f = t[i];
        if f != 0 {
            let call: unsafe extern "C" fn(u32) = core::mem::transmute(f);
            call(owner as u32);
        }
        i += 1;
    }
}

/// The module that holds `code`, else `data`, is held (`dkrt_menu_built`; the DIGIKIT menu calls it while the module's SETTINGS page is open): it has one more hold, so it is not unloaded or reloaded
/// (`reload::refusal`). Neither address in a module: no effect. UI task. Menus built with `dk_ui_menu_new` are not reported: core/ui detaches them when the module unloads.
#[no_mangle]
pub unsafe extern "C" fn dkrt_menu_built(code: usize, data: usize) {
    if let Some(rec) = menu_owner(code, data) {
        if let Some(e) = ModuleEntries::get(rec) {
            e.hold_menu();
        }
    }
}

/// The matching undo of `dkrt_menu_built` (`dkrt_menu_release`): the module that holds `code`, else `data`, has one menu less; the count stops at 0, so a release after a load
/// into the record (which starts the count at 0) changes nothing. UI task.
#[no_mangle]
pub unsafe extern "C" fn dkrt_menu_release(code: usize, data: usize) {
    if let Some(rec) = menu_owner(code, data) {
        if let Some(e) = ModuleEntries::get(rec) {
            e.release_menu();
        }
    }
}

/// The module record that owns a menu of `code`, else of `data`; `None` when neither address is in a module.
unsafe fn menu_owner(code: usize, data: usize) -> Option<usize> {
    let mut rec = poll_owner(code);
    if rec == POLL_OWNER_RUNTIME {
        rec = poll_owner(data);
    }
    (rec != POLL_OWNER_RUNTIME).then_some(rec as usize)
}

/// Is `f` in `[base, base + size)`? In the width of an address: the 64-bit difference of two 32-bit addresses gave the wrong answer on the device for an address below `base`
/// (the system package in its own block counted as inside the first module's range, so its menus were counted for that module and its polls dropped with it).
#[inline(always)]
pub(crate) fn in_range(f: u32, base: u32, size: u32) -> bool {
    f.wrapping_sub(base) < size
}

/// The module record whose loaded range holds `f`, or `POLL_OWNER_RUNTIME`.
unsafe fn poll_owner(f: usize) -> u8 {
    let mut rec = 0;
    while rec < REC_CEIL {
        if let Some(m) = ModuleEntries::loaded(rec) {
            if in_range(f as u32, m.base, m.size) {
                return rec as u8;
            }
        }
        rec += 1;
    }
    POLL_OWNER_RUNTIME
}

/// Free the poll slots and the unload-observer slots whose function lies in `[base, base + size)` (a file that is released, or whose load was refused after its `init`).
pub(crate) unsafe extern "C" fn poll_drop_range(base: u32, size: u32) {
    let obs = &mut *addr_of_mut!(DKRT_UNLOAD_OBSERVERS);
    let mut j = 0;
    while j < OBSERVERS {
        if obs[j] != 0 && (obs[j] as u64).wrapping_sub(base as u64) < size as u64 {
            obs[j] = 0;
        }
        j += 1;
    }
    let t = &mut *addr_of_mut!(DKRT_POLLS);
    let mut i = 0;
    while i < POLLS {
        if t[i] != 0 && in_range(t[i] as u32, base, size) {
            t[i] = 0;
            (*addr_of_mut!(DKRT_POLL_OWNER))[i] = POLL_OWNER_RUNTIME;
        }
        i += 1;
    }
}

/// Remove a function added with `dkrt_poll_add` (no effect when it is not there). Task context.
#[no_mangle]
pub unsafe extern "C" fn dkrt_poll_remove(f: usize) {
    let t = &mut *addr_of_mut!(DKRT_POLLS);
    let mut i = 0;
    while i < POLLS {
        if f != 0 && t[i] == f {
            t[i] = 0;
            (*addr_of_mut!(DKRT_POLL_OWNER))[i] = POLL_OWNER_RUNTIME;
        }
        i += 1;
    }
}

/// The header fields of the `.dkm` at store sector `first` (`DkrtScan.first`) into `out`, for the INFO page of the DIGIKIT menu: 0, `E_FORMAT` when
/// the file is not a `.dkm`, or the read error. The runtime reads the sector into its own DMA-safe buffer. Task context.
#[no_mangle]
pub unsafe extern "C" fn dkrt_module_header(first: u32, out: *mut DkrtModuleHeader) -> i32 {
    init_once();
    hooks::module_header(first, out)
}

/// The `index`th loaded module (in load-slot order) into `out`; returns 0, or `E_NOT_FOUND` past the end.
#[no_mangle]
pub unsafe extern "C" fn dkrt_module(index: u32, out: *mut DkrtModule) -> i32 {
    init_once();
    let mut seen = 0;
    let mut i = 0;
    while i < REC_CEIL {
        if let (Some(e), Some(m)) = (ModuleEntries::get(i), ModuleEntries::loaded(i)) {
            if seen == index {
                let o = &mut *out;
                o.name = m.name;
                o.version = m.version;
                o.base = m.base;
                o.size = m.size;
                o.path = *e.path();
                o.state = if m.used == 2 { MOD_LOADING } else { MOD_LOADED };
                let extra = hooks::module_extra(i);
                o.dsp_size = extra.dsp_size;
                o.menu = e.menu();
                o.ctx = extra.ctx;
                return OK;
            }
            seen += 1;
        }
        i += 1;
    }
    E_NOT_FOUND
}

/// Removed: the effect list of DIGIKIT > FX ROUTES now comes from the fx service's `Describe` words in the MODULES reply. The slot stays (the table of exports is append-only):
/// it lists no effect.
#[no_mangle]
pub unsafe extern "C" fn dkrt_fx(_index: u32, _out: *mut DkrtFx) -> i32 {
    E_NOT_FOUND
}

// ---- boot-time loading (finding 37) ---------------------------------------------------------------------------------------

/// `dkrt_selection_get(out)`: the saved selection (what the next boot loads). Always 0.
#[no_mangle]
pub unsafe extern "C" fn dkrt_selection_get(out: *mut DkrtSelection) -> i32 {
    init_once();
    selection::SavedSelection::get(out)
}

/// `dkrt_selection_set(sel)`: save the selection (two copies, sequence number, CRC); no effect until the next boot. 0 or `E_SEL_*`.
#[no_mangle]
pub unsafe extern "C" fn dkrt_selection_set(sel: *const DkrtSelection) -> i32 {
    init_once();
    selection::SavedSelection::set(sel)
}

/// `dkrt_selection_count()`: the paths of the saved selection, the tail's too (0 to `SEL_CEIL`), or `E_READ`.
#[no_mangle]
pub unsafe extern "C" fn dkrt_selection_count() -> i32 {
    init_once();
    selection::SavedSelection::count()
}

/// `dkrt_selection_path(index, out)`: path `index` of the saved selection (`SEL_PATH` bytes at `out`).
#[no_mangle]
pub unsafe extern "C" fn dkrt_selection_path(index: u32, out: *mut u8) -> i32 {
    init_once();
    selection::SavedSelection::path(index, out)
}

/// `dkrt_selection_begin(flags)`: start a new selection (a draft that was open is dropped).
#[no_mangle]
pub unsafe extern "C" fn dkrt_selection_begin(flags: u32) -> i32 {
    init_once();
    selection::OpenDraft::begin(flags)
}

/// `dkrt_selection_add(path)`: add a store path to the open draft.
#[no_mangle]
pub unsafe extern "C" fn dkrt_selection_add(path: *const u8) -> i32 {
    init_once();
    selection::OpenDraft::add(path)
}

/// `dkrt_selection_commit()`: save the open draft; no effect until the next boot.
#[no_mangle]
pub unsafe extern "C" fn dkrt_selection_commit() -> i32 {
    init_once();
    selection::OpenDraft::commit()
}

/// `dkrt_boot_info(out)`: safe mode and why, the boot counter, each selected module's result at this boot.
#[no_mangle]
pub unsafe extern "C" fn dkrt_boot_info(out: *mut DkrtBootInfo) {
    init_once();
    boot::boot_info(out)
}

/// `dkrt_boot_name(index, out)`: the file name held by selection index `index` (28 bytes, NUL padded).
#[no_mangle]
pub unsafe extern "C" fn dkrt_boot_name(index: u32, out: *mut u8) -> i32 {
    init_once();
    boot::name_copy(index as usize, out)
}

/// What `dkrt_restart` does to keep the working state (finding 40): bit 0 serializes the live project into the persistent arena
/// (`dkfw::project::serialize`), bit 1 writes the arena to the next boot record (`dkfw::storage::boot_record_write`, the firmware's own writer for
/// the OS-update path). The default is 0 (no save; the menu asks for a project save first): finding 40 has no edit that the save keeps,
/// and the serialize may race the firmware's BgWorker. 3 runs both steps, for the experiments of finding 40 (a host poke).
#[no_mangle]
pub static mut DKRT_SAVE_MODE: Aligned4 = Aligned4(0);

/// A word that is 4-aligned (the m68k ABI aligns `u32` to 2; the host pokes this one with aligned stores).
#[repr(C, align(4))]
pub struct Aligned4(pub u32);

/// Save the working state the way the firmware does before it flashes an update: the project into the arena, the arena into
/// the boot record. Runs in the UI task with interrupts enabled (the writer takes the eMMC mutex itself).
pub(crate) unsafe fn save_working_state() {
    let mode = read_volatile(addr_of!(DKRT_SAVE_MODE.0));
    if mode & 1 != 0 {
        crate::platform::project_serialize();
    }
    if mode & 2 != 0 {
        crate::platform::boot_record_write();
    }
}

/// MCF5441x eSDHC: offset of the present-state register (`PRSSTAT`); bits 0 to 2 are command inhibit, data inhibit and data line active.
const MCF5441X_ESDHC_PRSSTAT: u32 = 0x24;
/// Is a card transfer in flight? The card's eSDHC controller is the profile's (`[board] esdhc_base` of the device file); a device without one has no busy card.
pub(crate) unsafe extern "C" fn card_busy() -> bool {
    let p = crate::platform::profile();
    p.has_sdhc && read_volatile((p.esdhc_base + MCF5441X_ESDHC_PRSSTAT) as *const u32) & 7 != 0
}

/// The eSDHC present-state bit of the DAT0 line level (`DLSL[0]`): low while the card holds the line for busy.
const MCF5441X_ESDHC_DAT0: u32 = 1 << 24;
/// Is the card idle: no transfer in flight (`card_busy`) and the card's busy line (DAT0) released? A device without an eSDHC has an idle card.
pub(crate) unsafe fn card_idle() -> bool {
    let p = crate::platform::profile();
    !p.has_sdhc || {
        let state = read_volatile((p.esdhc_base + MCF5441X_ESDHC_PRSSTAT) as *const u32);
        state & 7 == 0 && state & MCF5441X_ESDHC_DAT0 != 0
    }
}

/// `dkrt_restart()`: leave the restart note (`restart_note`), write pending settings (`settings::flush_if_dirty`), save the working state (`save_working_state`), then the firmware's own soft reset: interrupts masked, console drained,
/// DDR word 0 cleared, `0x80` into `RCM.RCR`. Returns only when it refuses (`E_CARD_BUSY`: a card transfer is in flight; the
/// check is made again with interrupts masked, when no other task can start one). The order is `restart::run`'s.
#[no_mangle]
pub unsafe extern "C" fn dkrt_restart() -> i32 {
    init_once();
    crate::restart::restart(crate::restart_note::REASON_API)
}

/// The restart of a host or mailbox command: `dkrt_restart` with its own reason in the note.
pub(crate) unsafe fn restart_for(reason: u32) -> i32 {
    init_once();
    crate::restart::restart(reason)
}
