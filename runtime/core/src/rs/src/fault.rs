//! CPU exception capture (docs/findings/46-digikit-debug.md) and the hang record of a stopped DSP.
//!
//! The firmware's default exception handler loads a function pointer from a RAM word (anchor `cf.rtos.site.exc_hook_lit` is the 4-byte literal of
//! that load) and calls it with the stack pointer, which points at the hardware exception frame; the firmware's own function there prints
//! `EXCEPTION ...` and executes `halt`, so a fault hangs the device until the power is cycled (finding 37). The runtime points the word at
//! `dkrt_exc_hook` (core/platform, src/cf/platform.s: it saves d2-d7 and a2-a6, which are still the faulting code's, and calls `dkrt_exc`). `dkrt_exc` writes
//! a crash record into the keep area (`keep_base` of the device profile, above `cf.expansion`, which neither the firmware nor the boot code writes), flushes it to RAM
//! and soft-resets, the way `dkrt_restart` does, instead of halting.
//!
//! At the next boot `at_boot` finds the record, turns it into log events (so that `dklog crash` can read it back over the SysEx protocol), clears
//! it and tells the boot code, which counts the crashed boot as bad for safe mode. Whether RAM survives a soft reset on the real device is
//! open **[O]**: a probe word in the same area (`keep_probe`) logs, at every boot, whether the word from the boot before is still there; a
//! restart from the menu is the same reset, so one restart tells.
//!
//! Version 2 of the record (the fault trace): a kind word (`W_HKIND`: 1 CPU crash, 2 DSP stopped) and the DSP's site, id, step and diagnostic words after the
//! last events. A DSP stop is written by `write_hang` (from the heartbeat watch in watch.rs) the same way, then the soft reset. At the next boot either kind is
//! copied into the settings key `dk/fault` (`store_fault`), which stays until a newer fault replaces it; the ABOUT page reads that key.
use crate::dlog;
use crate::module_entries::ModuleEntries;
use crate::{platform::st, platform::PLATFORM};
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::keep_layout;
use dkrt_abi::module::Module;
use dkrt_abi::platform::Platform;
use dkrt_sdk::fault::Hang;
use dkrt_sdk::store::crc32_of;
use dkrt_sdk::*;

pub const MAGIC: u32 = 0x4352_5348; // "CRSH"
const VERSION: u32 = 2;
const PROBE_MAGIC: u32 = 0x4b45_4550; // "KEEP"
/// Where the probe sits in the keep area; the record is at its start (`dkrt_abi::keep_layout`).
const PROBE_AT: u32 = keep_layout::RAM_PROBE.at;

// word indices of the record
const W_MAGIC: usize = 0;
const W_VERSION: usize = 1;
const W_TIME: usize = 2;
const W_VEC: usize = 3; // vector | format << 8
const W_SR: usize = 4;
const W_PC: usize = 5;
const W_A7: usize = 6;
const W_STABLE: usize = 7;
const W_PHASE: usize = 8; // what the module code was doing: `dlog::PHASE_*` (init, tick, fini, a callback; 0: none)
const W_MODULE: usize = 9; // index of the module the record names (it holds the PC, or W_HSITE says it was running), u32::MAX: none
const W_FRAME0: usize = 10; // the first frame word as the CPU pushed it
const W_FAULTS: usize = 11; // exceptions seen since the handler was installed (a fault inside the handler)
const W_NAME: usize = 12; // 4 words: the first NAME_WORDS * 4 bytes of the module's name
/// The words of a name in the record.
const NAME_WORDS: usize = dkrt_sdk::fault::NAME_BYTES / 4;
const W_REGS: usize = 16; // d0-d7, a0-a7
const W_STACK: usize = 32; // 32 words from the interrupted stack pointer
const STACK_WORDS: usize = 32;
const W_TAILN: usize = 64;
const W_TAIL: usize = 65; // 8 events of 8 words
pub const TAIL: usize = 8;
// version 2: the kind and the DSP hang fields follow the last events
const W_HKIND: usize = W_TAIL + TAIL * 8; // 1 CPU crash, 2 DSP stopped, 3 panic
const W_HSITE: usize = W_HKIND + 1; // dkrt_sdk::fault::SITE_*: a DSP stop's site; SITE_RUNNING or 0 for a CPU crash
const W_HID: usize = W_HKIND + 2; // machine type (voice) or the effect table row's byte offset (effects)
const W_HSTAGE: usize = W_HKIND + 3; // the core step: 4 CALL, 5 RET
const W_HSTEP: usize = W_HKIND + 4; // the module step (DK_STEP), 0: none
const W_HLAST: usize = W_HKIND + 5; // the site's raw last word
const W_HRT: usize = W_HKIND + 6; // runtime version
const W_HDIAG: usize = W_HKIND + 7; // the DSP diagnostic words (DIAG_WORDS)
const W_HNAME: usize = W_HDIAG + dkrt_sdk::fault::DIAG_WORDS; // NAME_WORDS words: the module's name after its last `/`, what ABOUT shows the start of
const W_CRC: usize = W_HNAME + NAME_WORDS;
const REC_WORDS: usize = W_CRC + 1;
const _: () = assert!(
    keep_layout::CRASH_RECORD.at == 0 && REC_WORDS * 4 <= keep_layout::CRASH_RECORD.bytes as usize
);

/// The record area of a host test: the keep area of the device is device RAM.
#[cfg(test)]
static mut TEST_KEEP: [u32; 1024] = [0; 1024];

fn rec() -> *mut u32 {
    #[cfg(test)]
    return addr_of_mut!(TEST_KEEP) as *mut u32;
    #[cfg(not(test))]
    return PLATFORM.keep_base() as usize as *mut u32;
}

/// What `at_boot` found, kept for `dkrt_diag`, the proofs and the boot code.
#[no_mangle]
pub static mut DKRT_CRASH: CrashSeen = CrashSeen {
    found: 0,
    pc: 0,
    vec: 0,
    module: u32::MAX,
    stable: 0,
    ram_kept: 0,
    installed: 0,
    bad: 0,
    hang: 0,
    saved: 0,
    panic: 0,
    tail: 0,
};

#[repr(C)]
pub struct CrashSeen {
    pub found: u32,
    pub pc: u32,
    pub vec: u32,
    pub module: u32,
    /// The crashed boot had cleared its boot counter (it was past the stable period) when it crashed.
    pub stable: u32,
    /// The probe word of the boot before was in RAM.
    pub ram_kept: u32,
    /// The hook word has been pointed at `dkrt_exc_hook` of core/platform (1) / the anchor did not lead to a RAM word (0).
    pub installed: u32,
    /// A record was there but failed its CRC.
    pub bad: u32,
    /// The record was a DSP hang record (2: not a crash; `found` stays 0 and the boot counter is not touched).
    pub hang: u32,
    /// `dk/fault` was written from the record (result of the put: 1 written, 0 not).
    pub saved: u32,
    /// The record was a panic record of the runtime (1: not a crash; `found` stays 0 and the boot counter is not touched).
    pub panic: u32,
    /// The events of the record's tail (the last events before the stop, taken from the small ring at the crash).
    pub tail: u32,
}

pub fn seen() -> &'static CrashSeen {
    unsafe { &*addr_of!(DKRT_CRASH) }
}

/// Point the firmware's exception hook word at the platform adapter's `dkrt_exc_hook`. Called every UI pass: the firmware sets the word in its own boot, so the first
/// call must come after that, and a second setting would be caught by the next pass.
pub unsafe fn install() {
    if PLATFORM.install_exception_hook() {
        (*addr_of_mut!(DKRT_CRASH)).installed = 1;
    }
}

static mut IN_EXC: u32 = 0;

/// The exception handler proper (from `dkrt_exc_hook` of core/platform): `frame` is the hardware exception frame (format/vector/status word, then the PC); the
/// four words below it are d0, d1, a0, a1 as the firmware's default handler saved them; `saved` points at d2-d7, a2-a6 as saved by the hook.
/// Never returns.
#[no_mangle]
pub unsafe extern "C" fn dkrt_exc(frame: *const u32, saved: *const u32) -> ! {
    exc(frame, saved, as_abort)
}

fn as_abort(vec: u32, pc: u32) -> ! {
    panic_at(vec, pc)
}

/// The vector of `trap #7`: what the abort of a panic built with `-Cpanic=immediate-abort` executes. No service emits it yet (they panic through `dkc_panic`); the routing is ready for a build with that flag.
const VEC_ABORT: u32 = 32 + 7;
/// The bytes of a `trap` instruction; the frame's PC is the one after it.
const TRAP_BYTES: u32 = 2;

/// Is this exception the abort of a panic in loaded code? `trap #7` with its instruction in the arena, where every module and service file runs. Only a service file's
/// runtime (`dkrt-svc-rt`) panics by abort, so the arena bounds are the service code ranges for this purpose; a trap anywhere else is a CPU fault as before.
fn is_service_abort(vec: u32, pc: u32) -> bool {
    let (lo, hi) = crate::arena::bounds();
    let at = pc.wrapping_sub(TRAP_BYTES);
    vec == VEC_ABORT && at >= lo && at < hi
}

/// `dkrt_exc` with the panic entry given (it gets the vector and the PC of the trap's next instruction), so a host test sees the routing: a service's abort is the
/// panic record `dkc_panic` wrote before, anything else a CPU fault record.
unsafe fn exc(frame: *const u32, saved: *const u32, on_abort: fn(u32, u32) -> !) -> ! {
    let (vec, pc) = ((*frame >> 18) & 0xff, *frame.add(1));
    if is_service_abort(vec, pc) {
        on_abort(vec, pc)
    }
    let r = rec();
    let faults = read_volatile(addr_of!(IN_EXC));
    write_volatile(addr_of_mut!(IN_EXC), faults + 1);
    if faults != 0 {
        // a fault inside the handler: keep the first record (with the count) and reset
        write_volatile(r.add(W_FAULTS), faults + 1);
        PLATFORM.flush(PLATFORM.keep_base(), 64);
        PLATFORM.soft_reset()
    }
    write_volatile(r.add(W_MAGIC), 0); // an older record is not valid while this one is written
    let w0 = *frame;
    let pc = *frame.add(1);
    let fmt = w0 >> 28;
    let vec = (w0 >> 18) & 0xff;
    write_volatile(r.add(W_VERSION), VERSION);
    write_volatile(r.add(W_TIME), crate::platform::fw_blocks().unwrap_or(0));
    write_volatile(r.add(W_VEC), vec | fmt << 8);
    write_volatile(r.add(W_SR), w0 & 0xffff);
    write_volatile(r.add(W_PC), pc);
    write_volatile(r.add(W_FRAME0), w0);
    write_volatile(r.add(W_FAULTS), 1);
    // the interrupted stack pointer: the frame, 8 bytes, and the alignment padding the CPU recorded in the format
    let a7 = (frame as u32)
        .wrapping_add(8)
        .wrapping_add(fmt.wrapping_sub(4) & 3);
    write_volatile(r.add(W_A7), a7);
    // registers: d0, d1, a0, a1 below the frame (the default handler's movem), d2-d7, a2-a6 from the hook
    let mut i = 0;
    while i < 16 {
        write_volatile(r.add(W_REGS + i), 0);
        i += 1;
    }
    write_volatile(r.add(W_REGS), *frame.sub(4));
    write_volatile(r.add(W_REGS + 1), *frame.sub(3));
    write_volatile(r.add(W_REGS + 8), *frame.sub(2));
    write_volatile(r.add(W_REGS + 9), *frame.sub(1));
    i = 0;
    while i < 6 {
        write_volatile(r.add(W_REGS + 2 + i), *saved.add(i));
        i += 1;
    }
    i = 0;
    while i < 5 {
        write_volatile(r.add(W_REGS + 10 + i), *saved.add(6 + i));
        i += 1;
    }
    write_volatile(r.add(W_REGS + 15), a7);
    copy_stack(r, a7);
    // the state of the runtime: boot stable, what module code was running, the module that holds the PC or else was running
    write_volatile(r.add(W_STABLE), crate::boot::info().stable);
    write_volatile(r.add(W_PHASE), u32::from(dlog::current_phase()));
    write_volatile(r.add(W_MODULE), u32::MAX);
    i = 0;
    while i < NAME_WORDS {
        write_volatile(r.add(W_NAME + i), 0);
        write_volatile(r.add(W_HNAME + i), 0);
        i += 1;
    }
    let holder = (0..dkrt_abi::REC_CEIL).find_map(|m| {
        ModuleEntries::loaded(m)
            .filter(|md| pc >= md.base && pc < md.base.wrapping_add(md.size))
            .map(|md| (m, md))
    });
    // a module's call into the firmware or the runtime: the PC is in no module
    let running = if holder.is_none() {
        running_module(w0 & 0xffff)
    } else {
        None
    };
    if let Some((m, md)) = holder.or(running) {
        write_module(r, m, md);
    }
    // the last events of the log
    write_tail(r);
    i = 0;
    while i < W_HNAME - W_HKIND - 1 {
        write_volatile(r.add(W_HKIND + 1 + i), 0);
        i += 1;
    }
    if running.is_some() {
        write_volatile(r.add(W_HSITE), dkrt_sdk::fault::SITE_RUNNING);
    }
    write_volatile(r.add(W_HKIND), dkrt_sdk::fault::KIND_CPU);
    write_volatile(r.add(W_HRT), RUNTIME_VERSION);
    seal(true);
    loop {}
}

/// The interrupt priority mask of the status register.
const SR_IPL: u32 = 0x0700;

/// The module whose code the runtime is running (`dlog::current_source`), by number. `None` in an interrupt (`sr` of the exception frame has a level: the code that
/// faulted is not the module's call), with no module call in progress (phase none), and for a source with no entry. The source is one word for all tasks and the handler
/// does not know which task set it, so a fault in another task while a module's call waits or is preempted still names that module.
unsafe fn running_module(sr: u32) -> Option<(usize, &'static Module)> {
    if sr & SR_IPL != 0 || dlog::current_phase() == dlog::PHASE_NONE {
        return None;
    }
    let m = usize::from(dlog::current_source()).checked_sub(1)?;
    ModuleEntries::named(m).map(|md| (m, md))
}

/// Name module record `m` in the record: its number, its name and the short name.
unsafe fn write_module(r: *mut u32, m: usize, md: &Module) {
    write_volatile(r.add(W_MODULE), m as u32);
    let mut i = 0;
    while i < NAME_WORDS {
        write_volatile(
            r.add(W_NAME + i),
            dlog::word_of(md.name.as_ptr(), 4 * i, 32),
        );
        i += 1;
    }
    write_short_name(r, &md.name);
}

/// 32 stack words from `a7` into the record, when the pointer is in DDR and they fit (else 0).
unsafe fn copy_stack(r: *mut u32, a7: u32) {
    let ddr = PLATFORM.profile();
    let mut i = 0;
    while i < STACK_WORDS {
        let at = a7.wrapping_add(4 * i as u32);
        let ok = a7 & 3 == 0 && a7 >= ddr.ddr_base && at < ddr.ddr_base + ddr.ddr_bytes - 4;
        write_volatile(
            r.add(W_STACK + i),
            if ok {
                read_volatile(at as usize as *const u32)
            } else {
                0
            },
        );
        i += 1;
    }
}

/// Write the short name of a module (the part of its name after the last `/`, up to `NAME_BYTES`, NUL padded) into `W_HNAME`.
unsafe fn write_short_name(r: *mut u32, name: &[u8; 32]) {
    let mut start = 0;
    let mut i = 0;
    while i < 32 && name[i] != 0 {
        if name[i] == b'/' {
            start = i + 1;
        }
        i += 1;
    }
    let mut k = 0;
    while k < NAME_WORDS {
        let mut b = [0u8; 4];
        let mut j = 0;
        while j < 4 {
            let at = start + 4 * k + j;
            if at < 32 && 4 * k + j < dkrt_sdk::fault::NAME_BYTES && name[at] != 0 {
                // the name ends at its NUL: later bytes are 0
                b[j] = name[at];
            }
            j += 1;
        }
        write_volatile(r.add(W_HNAME + k), u32::from_be_bytes(b));
        k += 1;
    }
}

/// The CRC, the magic last and the flush; then the soft reset when `reset` (which does not return).
unsafe fn seal(reset: bool) {
    let r = rec();
    let mut v = [0u32; REC_WORDS];
    let mut i = 0;
    while i < W_CRC {
        v[i] = read_volatile(r.add(i));
        i += 1;
    }
    v[W_MAGIC] = MAGIC; // the CRC covers the magic, which is written last
    let crc = crc32_of(v.as_ptr() as *const u8, W_CRC * 4);
    write_volatile(r.add(W_CRC), crc);
    write_volatile(r.add(W_MAGIC), MAGIC); // the record is valid from here
    PLATFORM.flush(PLATFORM.keep_base(), (REC_WORDS * 4) as u32);
    if reset {
        PLATFORM.soft_reset()
    }
}

/// Start a record of `kind` (version 2) for the hang and the panic: zero it (the magic first, so an older record is not valid while this one is
/// written), then the header every kind has: version, time, stable, no module, the last events and the runtime version.
unsafe fn begin(kind: u32) {
    let r = rec();
    write_volatile(r.add(W_MAGIC), 0);
    let mut i = 2;
    while i < W_CRC {
        write_volatile(r.add(i), 0);
        i += 1;
    }
    write_volatile(r.add(W_VERSION), VERSION);
    write_volatile(r.add(W_TIME), crate::platform::fw_blocks().unwrap_or(0));
    write_volatile(r.add(W_STABLE), crate::boot::info().stable);
    write_volatile(r.add(W_MODULE), u32::MAX);
    write_tail(r);
    write_volatile(r.add(W_HKIND), kind);
    write_volatile(r.add(W_HRT), RUNTIME_VERSION);
}

/// The name a panic record carries (what ABOUT shows after `IN`).
const PANIC_NAME: [u8; dkrt_sdk::fault::NAME_BYTES] = *b"runtime\0\0\0\0\0\0\0\0\0";

/// A panic of the runtime's Rust code: `panic_handler` calls this. The toolchain strips the file and line of a panic, so nothing of `PanicInfo` is used;
/// the record holds the stack (the return addresses lead to the panicking code). The settings store is not touched: the panic may be inside it. Never returns.
pub extern "C" fn panic() -> ! {
    panic_at(0, 0)
}

/// The panic record, with the vector and the PC of the exception that led to it (the abort of a service file, `trap #7`); 0 and 0 for a call of `panic`. The record's
/// PC and vector words are free in a panic record, and `at_boot` carries the PC into `dk/fault` (`at`), so the fault shows where in the arena the abort sat.
fn panic_at(vec: u32, pc: u32) -> ! {
    unsafe {
        // the first fault only: a panic inside this function, or after a CPU exception, keeps the record
        if read_volatile(addr_of!(IN_EXC)) != 0 {
            loop {}
        }
        write_volatile(addr_of_mut!(IN_EXC), 1);
        begin(dkrt_sdk::fault::KIND_PANIC);
        let r = rec();
        write_volatile(r.add(W_VEC), vec);
        write_volatile(r.add(W_PC), pc);
        let mark = 0u32;
        let a7 = DevAddr::of_static(core::hint::black_box(addr_of!(mark))).get();
        write_volatile(r.add(W_A7), a7);
        copy_stack(r, a7);
        let mut k = 0;
        while k < NAME_WORDS {
            let n = &PANIC_NAME[4 * k..4 * k + 4];
            let w = u32::from_be_bytes([n[0], n[1], n[2], n[3]]);
            write_volatile(r.add(W_NAME + k), w);
            write_volatile(r.add(W_HNAME + k), w);
            k += 1;
        }
        // in safe mode a reset would loop; during an OS upgrade the device must not reset
        let reset = panic_resets(&PLATFORM, crate::boot::info().safe);
        seal(reset);
        loop {}
    }
}

/// Does a panic end in a soft reset? Not in safe mode (a reset would loop) and not during an OS upgrade (the device must not reset).
pub(crate) fn panic_resets<P: Platform>(p: &P, safe: u32) -> bool {
    safe == 0 && !p.os_upgrade_active()
}

/// Write the hang record of a stopped DSP (version 2, kind 2) into the keep area and soft-reset. Never returns.
pub unsafe fn write_hang(h: &Hang) -> ! {
    begin(dkrt_sdk::fault::KIND_DSP);
    let r = rec();
    let mut i;
    if let Some(md) = ModuleEntries::named(h.module) {
        write_module(r, h.module, md);
    }
    write_volatile(r.add(W_HSITE), h.site);
    write_volatile(r.add(W_HID), h.id);
    write_volatile(r.add(W_HSTAGE), h.stage);
    write_volatile(r.add(W_HSTEP), h.step);
    write_volatile(r.add(W_HLAST), h.last);
    i = 0;
    while i < dkrt_sdk::fault::DIAG_WORDS {
        write_volatile(r.add(W_HDIAG + i), h.diag[i]);
        i += 1;
    }
    seal(true);
    loop {}
}

/// The last `TAIL` events of the log that `fault::tail_keeps` accepts into the record (`W_TAIL`, `W_TAILN`), newest first. The periodic info
/// events (`HEALTH`, `DSP_DIAG`) are skipped, so a burst of them does not push out the boot's `MOD_LOAD` and `MOD_DSP` results. The walk goes
/// back until `TAIL` events are kept or the ring starts.
unsafe fn write_tail(r: *mut u32) {
    let (oldest, newest) = dlog::range();
    let mut n = 0usize;
    let mut seq = newest;
    while n < TAIL && seq >= oldest.max(1) {
        let mut b = [0u8; 32];
        if !dlog::copy_event(seq, b.as_mut_ptr()) {
            break;
        }
        let kind = ((b[8] as u16) << 8) | b[9] as u16;
        let flags = ((b[10] as u16) << 8) | b[11] as u16;
        if dkrt_sdk::fault::tail_keeps(kind, flags) {
            let mut k = 0;
            while k < 8 {
                write_volatile(
                    r.add(W_TAIL + 8 * n + k),
                    dkrt_abi::mem::rd32(b.as_ptr().add(4 * k)),
                );
                k += 1;
            }
            n += 1;
        }
        seq -= 1;
    }
    write_volatile(r.add(W_TAILN), n as u32);
}

/// At boot: the keep area may hold the crash record of the boot before. Logs it (events a host can read), clears it, and returns whether it
/// was there. The summary stays in `DKRT_CRASH`.
pub unsafe fn at_boot() -> bool {
    let r = rec() as *const u32;
    let c = &mut *addr_of_mut!(DKRT_CRASH);
    if read_volatile(r.add(W_MAGIC)) != MAGIC {
        return false;
    }
    let mut v = [0u32; REC_WORDS];
    let mut i = 0;
    while i < REC_WORDS {
        v[i] = read_volatile(r.add(i));
        i += 1;
    }
    // clear first: a record that crashes the boot again must not be found a third time
    write_volatile(rec().add(W_MAGIC), 0);
    PLATFORM.flush(PLATFORM.keep_base(), 64);
    if v[W_VERSION] != VERSION || crc32_of(v.as_ptr() as *const u8, W_CRC * 4) != v[W_CRC] {
        c.bad = 1;
        dlog::ev(logk::CRASH_FOUND, logk::F_ERROR, [0, 0, 0, 0, 0xbad]);
        return true;
    }
    *addr_of_mut!(KEPT) = v;
    write_volatile(addr_of_mut!(KEPT_OK), true);
    c.tail = v[W_TAILN].min(TAIL as u32);
    let e = logk::F_ERROR;
    let kind = v[W_HKIND];
    let module_idx = v[W_MODULE];
    let mut f = dkrt_sdk::fault::Fault::empty();
    f.kind = kind;
    f.runtime = v[W_HRT];
    f.at = v[W_PC];
    let mut k = 0;
    while k < NAME_WORDS {
        f.name[4 * k..4 * k + 4].copy_from_slice(&v[W_HNAME + k].to_be_bytes());
        k += 1;
    }
    if kind == dkrt_sdk::fault::KIND_DSP {
        // a hang record: not a crash of the ColdFire, so the boot counter is not touched; boot.rs turns it into safe mode (SAFE_DSP)
        c.hang = 2;
        c.module = module_idx;
        f.site = v[W_HSITE];
        f.stage = v[W_HSTAGE];
        f.id = v[W_HID];
        f.step = v[W_HSTEP];
        f.at = v[W_HLAST];
        dlog::ev(
            logk::FAULT_FOUND,
            e,
            [
                kind | f.site << 8 | f.stage << 16,
                f.id,
                f.step,
                f.at,
                module_idx,
            ],
        );
        dlog::ev(
            logk::CRASH_MOD,
            e,
            [module_idx, 0, v[W_NAME], v[W_NAME + 1], v[W_NAME + 2]],
        );
        log_detail(&v);
        c.saved = store_fault(&f);
        return true;
    }
    if kind == dkrt_sdk::fault::KIND_PANIC {
        // a panic record: the PC only for a service's abort (else 0), the stack holds the way to the panic; boot.rs turns it into safe mode (SAFE_PANIC)
        c.panic = 1;
        c.module = module_idx;
        dlog::ev(logk::FAULT_FOUND, e, [kind, v[W_A7], 0, 0, module_idx]);
        log_detail(&v);
        c.saved = store_fault(&f);
        return true;
    }
    f.site = v[W_HSITE]; // SITE_RUNNING: the module was running and does not hold the PC
    c.found = 1;
    c.pc = v[W_PC];
    c.vec = v[W_VEC] & 0xff;
    c.module = v[W_MODULE];
    c.stable = v[W_STABLE];
    dlog::ev(
        logk::CRASH_FOUND,
        e,
        [v[W_PC], v[W_VEC], v[W_SR], v[W_A7], v[W_TIME]],
    );
    dlog::ev(
        logk::CRASH_MOD,
        e,
        [
            v[W_MODULE],
            v[W_PHASE] | v[W_STABLE] << 16,
            v[W_NAME],
            v[W_NAME + 1],
            v[W_NAME + 2],
        ],
    );
    dlog::ev(
        logk::CRASH_MOD,
        e,
        [0x100, v[W_FRAME0], v[W_FAULTS], v[W_NAME + 3], f.site],
    );
    dlog::ev(logk::FAULT_FOUND, e, [kind, 0, 0, f.at, module_idx]);
    log_detail(&v);
    c.saved = store_fault(&f);
    true
}

/// The record found at boot, kept for a log sink that is set later (`replay_detail`).
static mut KEPT: [u32; REC_WORDS] = [0; REC_WORDS];
static mut KEPT_OK: bool = false;

/// The long part of a found record as events: the DSP words of a hang, the registers of a crash, the stack, the tail. The runtime's small ring does not keep
/// these kinds (`dlog::keeps`); a sink gets them from `replay_detail`.
unsafe fn log_detail(v: &[u32; REC_WORDS]) {
    let e = logk::F_ERROR;
    let kind = v[W_HKIND];
    let mut k = 0;
    if kind == dkrt_sdk::fault::KIND_DSP {
        while k < dkrt_sdk::fault::DIAG_WORDS {
            dlog::ev(
                logk::DSP_DIAG,
                e,
                [
                    (dkrt_sdk::fault::DIAG_WORDS as u32) << 8 | (k / 4) as u32,
                    v[W_HDIAG + k],
                    v[W_HDIAG + k + 1],
                    v[W_HDIAG + k + 2],
                    v[W_HDIAG + k + 3],
                ],
            );
            k += 4;
        }
    } else {
        if kind != dkrt_sdk::fault::KIND_PANIC {
            while k < 16 {
                dlog::ev(
                    logk::CRASH_REG,
                    e,
                    [
                        k as u32,
                        v[W_REGS + k],
                        v[W_REGS + k + 1],
                        v[W_REGS + k + 2],
                        v[W_REGS + k + 3],
                    ],
                );
                k += 4;
            }
        }
        log_stack(v);
    }
    log_tail(v);
}

/// A log sink was just set: give it the detail of the record found at boot, which the small ring left out.
pub unsafe fn replay_detail() {
    if read_volatile(addr_of!(KEPT_OK)) {
        log_detail(&*addr_of!(KEPT));
    }
}

/// The stack words of the record as `CRASH_STACK` events (four words each).
unsafe fn log_stack(v: &[u32; REC_WORDS]) {
    let e = logk::F_ERROR;
    let mut k = 0;
    while k < STACK_WORDS {
        dlog::ev(
            logk::CRASH_STACK,
            e,
            [
                k as u32,
                v[W_STACK + k],
                v[W_STACK + k + 1],
                v[W_STACK + k + 2],
                v[W_STACK + k + 3],
            ],
        );
        k += 4;
    }
}

/// The events before the stop, oldest first, two log events each: (seq, time, kind << 16 | flags) and the five arguments.
unsafe fn log_tail(v: &[u32; REC_WORDS]) {
    let e = logk::F_ERROR;
    let n = v[W_TAILN].min(TAIL as u32) as usize;
    let mut t = n;
    while t > 0 {
        t -= 1;
        let b = W_TAIL + 8 * t;
        dlog::ev(
            logk::CRASH_TAIL,
            e,
            [v[b], v[b + 1], v[b + 2], v[b + 3], v[b + 4]],
        );
        dlog::ev(logk::CRASH_TAIL, e, [v[b], v[b + 5], v[b + 6], v[b + 7], 1]);
    }
}

/// Keep the fault as the settings key `dk/fault` and write the record to the card at once (not after the 2 s delay): the next fault replaces it.
/// Returns 1 when both worked.
unsafe fn store_fault(f: &dkrt_sdk::fault::Fault) -> u32 {
    let b = f.encode();
    let put = crate::settings::put(dkrt_sdk::fault::KEY, &b);
    let flushed = crate::settings::flush();
    (put == OK && flushed == OK) as u32
}

/// The probe word: log whether the one from the boot before is still in RAM, then write a new one.
pub unsafe fn keep_probe() {
    let p = (PLATFORM.keep_base() + PROBE_AT) as usize as *mut u32;
    let c = &mut *addr_of_mut!(DKRT_CRASH);
    let magic = read_volatile(p);
    let gen = read_volatile(p.add(1));
    let kept = magic == PROBE_MAGIC && read_volatile(p.add(2)) == !gen;
    c.ram_kept = kept as u32;
    dlog::ev(
        logk::RAM_KEEP,
        dlog::INFO,
        [kept as u32, if kept { gen } else { 0 }, 0, 0, 0],
    );
    let ngen = if kept { gen.wrapping_add(1) } else { 1 };
    write_volatile(p, PROBE_MAGIC);
    write_volatile(p.add(1), ngen);
    write_volatile(p.add(2), !ngen);
    PLATFORM.flush(PLATFORM.keep_base() + PROBE_AT, 16);
}

#[cfg(test)]
pub(crate) mod tests;
