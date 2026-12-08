//! `BootFns`: the boot record the resident core keeps (`boot.rs`): what the package reports as it loads, takes down and reloads modules. The per-module rows are in the
//! modules' entries (`ModuleEntry`), which the resident reads through `DKRT_INDEX`; the calls here are the events that change a row or a counter.

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BootFns {
    /// A module's load ended: `k`, its path, the result, its missing needs (`NEEDS_LEN` bytes) and its name (`LOG_NAME` bytes). The log events and the counters; the module's
    /// row is the caller's (the boot loop's rows, or `account_load`).
    pub report_module: unsafe extern "C" fn(
        k: u32,
        path: *const u8,
        result: i32,
        missing: *const u8,
        name: *const u8,
    ),
    /// A provider file's load ended: its path and length, the result, its hash and its base.
    pub report_provider:
        unsafe extern "C" fn(path: *const u8, len: u32, result: i32, hash: u32, base: u32),
    /// The DSP part of the module at index `idx` ended with `result`: its row, the loaded count and the log event.
    pub report_dsp: unsafe extern "C" fn(idx: u32, result: i32),
    /// The module at `idx` was taken down because a service it needs failed: FAILED with `code`.
    pub report_taken_down: unsafe extern "C" fn(idx: u32, code: i32),
    /// A live job starts to load index `k` (a load into a free index, or the load half of a reload): an ACTIVE module's loaded count drops and its row is INIT again.
    pub begin_live: unsafe extern "C" fn(k: u32),
    /// The index a live job loads the file at `path` into: 0 and the index in `*out`, or an `E_*` code; `live` is `BOOT_ROWS` flags.
    pub live_index: unsafe extern "C" fn(path: *const u8, live: *const bool, out: *mut u32) -> i32,
    /// The record of a finished live load: `k`, its path, the result, its missing needs and its name.
    pub account_load: unsafe extern "C" fn(
        k: u32,
        path: *const u8,
        result: i32,
        missing: *const u8,
        name: *const u8,
    ),
    /// The `LOADS` reply body (version 2) into `out` (`loads_len(SEL_V1_PATHS)` bytes): the first `SEL_V1_PATHS` modules; the bytes written.
    pub loads: unsafe extern "C" fn(out: *mut u8) -> u32,
    /// The `LOADS` reply body (version 3) from module `start` into `out` (`room` bytes): the page of as many modules as fit; the bytes written.
    pub loads_page: unsafe extern "C" fn(start: u32, out: *mut u8, room: u32) -> u32,
}
