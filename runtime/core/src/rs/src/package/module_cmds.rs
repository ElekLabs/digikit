//! The upload commands about modules: MODULES, LOADS and SELECT, and the commands that modules register (`dk_host_register`).

use crate::package::modules_request::{ModulesRequest, KIND_MODULE, KIND_SERVICE};
use crate::package::package_identity::PackageIdentity;
use crate::package::resident::transport::{rbody, reply};
use crate::package::resident::{boot, dlog};
use core::ptr::{addr_of, addr_of_mut};
use dkrt_abi::mem::wr32;
use dkrt_sdk::proto::*;
use dkrt_sdk::OK;

/// Sections `put_sections` refused since the boot: a service that wrote more than `DESCRIBE_WORDS` words for one record, or a record with more sections than the count byte holds. The
/// host sees the record without that section; this count (`describe_refused`) is how the refusal shows.
static mut DESCRIBE_REFUSED: u32 = 0;

/// How many sections `put_sections` refused since the boot (see `DESCRIBE_REFUSED`).
pub(crate) fn describe_refused() -> u32 {
    unsafe { *addr_of!(DESCRIBE_REFUSED) }
}

fn count_refused(n: u32) {
    unsafe { *addr_of_mut!(DESCRIBE_REFUSED) = (*addr_of!(DESCRIBE_REFUSED)).wrapping_add(n) };
}

// the section count is one byte, and the table has at most `PROVIDER_MAX` rows: a record never has more sections than the byte holds
const _: () = assert!(dkrt_sdk::PROVIDER_MAX <= u8::MAX as usize);

/// The sections of module record `owner` (a record index + 1) in a MODULES reply, into `out`: `u8 n_sections`, then per section `u32 service name hash, u8 n, n words` (big
/// endian), in the table's order. A service that has no word for the record gives no section. The core reads no meaning into the words. The length written, or `None` when the
/// sections do not fit `out` (the caller ends the page before the record).
pub(crate) unsafe fn put_sections(
    table: &dkrt_abi::service::ServiceTable,
    owner: u8,
    out: &mut [u8],
) -> Option<usize> {
    let mut at = 1usize;
    let mut n = 0u8;
    let mut fits = !out.is_empty();
    let refused = table.describe(owner, |name, words| {
        let end = at + 5 + 4 * words.len();
        if n == u8::MAX {
            count_refused(1);
            return;
        }
        if !fits || end > out.len() {
            fits = false;
            return;
        }
        out[at..at + 4].copy_from_slice(&name.to_be_bytes());
        out[at + 4] = words.len() as u8;
        let mut k = 0;
        while k < words.len() {
            out[at + 5 + 4 * k..at + 9 + 4 * k].copy_from_slice(&words[k].to_be_bytes());
            k += 1;
        }
        at = end;
        n += 1;
    });
    count_refused(refused);
    if !fits {
        return None;
    }
    out[0] = n;
    Some(at)
}

/// The fixed part of a MODULES record: `u8 index` to `u32 dsp_len`, with `u8 kind` after the index in the kinds form.
pub(crate) struct Fixed {
    pub(crate) index: u8,
    /// `KIND_MODULE` or `KIND_SERVICE` in the kinds form; `None` in the old form, whose record has no kind byte.
    pub(crate) kind: Option<u8>,
    pub(crate) name: [u8; 32],
    pub(crate) version: u32,
    /// The runtime version the module needs.
    pub(crate) needs: u32,
    /// The module's Workbench instance token (0: it has no descriptor).
    pub(crate) token: u32,
    pub(crate) cf_base: u32,
    pub(crate) cf_size: u32,
    pub(crate) dsp_off: u32,
    pub(crate) dsp_len: u32,
}

impl Fixed {
    /// The bytes of the fixed part: `RECORD_FIXED`, and one more for the kind byte.
    fn len(&self) -> usize {
        RECORD_FIXED + usize::from(self.kind.is_some())
    }
}

/// One record of the MODULES reply into `out`: the fixed part (61 bytes, 62 with the kind) and the sections of module record `fixed.index` (`put_sections`). The length written, or
/// `None` when it does not fit `out`.
pub(crate) unsafe fn put_record(
    table: &dkrt_abi::service::ServiceTable,
    fixed: &Fixed,
    out: &mut [u8],
) -> Option<usize> {
    let head = fixed.len();
    if out.len() <= head {
        return None;
    }
    let sections = put_sections(table, fixed.index + 1, &mut out[head..])?;
    put_fixed(fixed, out);
    Some(head + sections)
}

/// One loaded service as a record of the MODULES reply into `out`: the fixed part of a module record with the service's name, version, extent and, in place of the Workbench
/// token, the content hash of the file it was loaded from (`Fixed::token`), and no sections. The record index is `SERVICE_RECORD_BASE` + slot in the old form and the loader's record
/// (`PROVIDER_BASE` and up) in the kinds form, where the kind byte says it is a service. The length written, or `None` when it does not fit `out`.
pub(crate) fn put_service_record(fixed: &Fixed, out: &mut [u8]) -> Option<usize> {
    let head = fixed.len();
    if out.len() <= head {
        return None;
    }
    put_fixed(fixed, out);
    out[head] = 0;
    Some(head + 1)
}

fn put_fixed(fixed: &Fixed, out: &mut [u8]) {
    out[0] = fixed.index;
    let mut at = 1;
    if let Some(kind) = fixed.kind {
        out[1] = kind;
        at = 2;
    }
    out[at..at + 32].copy_from_slice(&fixed.name);
    at += 32;
    let words = [
        fixed.version,
        fixed.needs,
        fixed.token,
        fixed.cf_base,
        fixed.cf_size,
        fixed.dsp_off,
        fixed.dsp_len,
    ];
    let mut k = 0;
    while k < words.len() {
        out[at + 4 * k..at + 4 + 4 * k].copy_from_slice(&words[k].to_be_bytes());
        k += 1;
    }
}

/// The fixed part of record `rec`'s MODULES record under `req`: a module's, or a service's (the file hash in the token word, no runtime need, no DSP range).
unsafe fn fixed_of(req: &ModulesRequest, rec: usize) -> Fixed {
    let m = crate::package::records::module(rec);
    let service = rec >= dkrt_abi::PROVIDER_BASE;
    let col = crate::package::dsp::col();
    Fixed {
        index: req.wire_index(rec) as u8,
        kind: req
            .has_kinds()
            .then_some(if service { KIND_SERVICE } else { KIND_MODULE }),
        name: m.name,
        version: m.version,
        needs: if service {
            0
        } else {
            crate::package::records::runtime(rec)
        },
        token: if service {
            crate::package::records::hash(rec)
        } else {
            crate::package::module_ui::instance(rec)
        },
        cf_base: m.base,
        cf_size: m.size,
        dsp_off: if service { 0 } else { col.mod_off[rec] },
        dsp_len: if service { 0 } else { col.mod_len[rec] },
    }
}

/// MODULES: the loaded modules and what they hold. Body: `u8 start` (a wire index), then optionally `u8 flags` (`ModulesRequest`). Reply: `u32 arena_free, arena_largest, dsp_free,
/// dsp_largest`, `u8 total` (the records the request lists that are loaded), `u8 n` (records in this reply), then per record `u8 index`, `name[32]`, `u32 version`, 8 bytes (`u32` the
/// runtime version the module needs, then its Workbench instance token, 0 if it has no descriptor), `u32 cf_base, cf_size, dsp_off, dsp_len` (the fixed part ends here, 61 bytes), `u8 n_sections`
/// and per section `u32 service name hash, u8 n, n words` (`put_sections`: what the loaded services hold for the record, by their `Describe` part; a service with nothing gives
/// no section; the core reads no meaning into the words). A reply holds the records from `start` on that fit; the host asks again from the last index + 1 until it has `total`.
///
/// With bit 0 of the flags (capability `SERVICE_LIST`) the reply goes on with the loaded services after the modules, one record each (`put_service_record`). With bit 1
/// (capability `PAGED_LISTS`) every record carries `u8 kind` after its index and the index is the record number, so the reply lists all `REC_CEIL` module records; without it the
/// reply lists the first eight modules and the services at `SERVICE_RECORD_BASE` + slot, as before the module limit rose (`ModulesRequest`).
pub(crate) unsafe fn cmd_modules(seq: u32, body: *const u8, blen: usize) -> i32 {
    let body = if blen == 0 {
        &[]
    } else {
        core::slice::from_raw_parts(body, blen)
    };
    let Some(req) = ModulesRequest::parse(body) else {
        return reply(CMD_MODULES, seq, E_MSG, 0);
    };
    let rb = rbody().add(1);
    let (af, al) = crate::package::resident::arena::stats();
    let (df, dl) = crate::package::dsp::area_stats();
    wr32(rb, af);
    wr32(rb.add(4), al);
    wr32(rb.add(8), df);
    wr32(rb.add(12), dl);
    let mut total = 0u8;
    let mut i = 0;
    while i < dkrt_abi::REC_MAX {
        if crate::package::records::module(i).used != 0 && req.lists(i) {
            total += 1;
        }
        i += 1;
    }
    *rb.add(16) = total;
    // the identity is the last part of the reply: the records leave room for it
    let tail = if req.has_identity() {
        PackageIdentity::BYTES
            + if req.has_file() {
                PackageIdentity::FILE_BYTES
            } else {
                0
            }
    } else {
        0
    };
    let room = dkrt_abi::command::REPLY_BODY_MAX - 1 - tail;
    let table = crate::package::handlers::services();
    let mut at = 18usize;
    let mut n = 0u8;
    i = 0;
    while i < dkrt_abi::REC_MAX {
        if crate::package::records::module(i).used == 0 || !req.on_page(i) {
            i += 1;
            continue;
        }
        let fixed = fixed_of(&req, i);
        let out = core::slice::from_raw_parts_mut(rb.add(at), room.saturating_sub(at));
        // a record whose sections do not fit ends the page
        let put = if i >= dkrt_abi::PROVIDER_BASE {
            put_service_record(&fixed, out)
        } else {
            put_record(&table, &fixed, out)
        };
        let Some(len) = put else {
            break;
        };
        at += len;
        n += 1;
        i += 1;
    }
    *rb.add(17) = n;
    if tail != 0 {
        PackageIdentity::THIS.write(&mut *(rb.add(at) as *mut [u8; PackageIdentity::BYTES]));
        if req.has_file() {
            let out = rb.add(at + PackageIdentity::BYTES) as *mut [u8; PackageIdentity::FILE_BYTES];
            PackageIdentity::write_file(&mut *out);
        }
    }
    reply(CMD_MODULES, seq, OK, at + tail)
}

/// The bytes of the fixed part of a MODULES record: `u8 index` to `u32 dsp_len`.
const RECORD_FIXED: usize = 61;

/// LOADS: what this boot's selection did. Body: none for the version 2 reply, or `u8 start` for the version 3 reply (capability `PAGED_LISTS`). Version 2 reply
/// (`dkrt_abi::state::loads_v2`): `u8 version` (2), `u8 n` (the modules of the selection, at most 8), then per module in selection order `i32 result` (`OK`, a negative `E_*`, or
/// LOADING while its DSP part is going), `u8 state` (`[load.state]`), 3 zero bytes, `u32 detail[2]` (what the plan refused on), `needs[12]` (with E_IMPORT: the module its imports
/// need that is not in the image, without `core/`, NUL padded; else zeros) and `name[28]` (the file name of its path, NUL padded). Version 3 (`loads_v3`): `u8 version` (3), `u8 total`
/// (the modules of the selection), `u8 start`, `u8 n`, then `n` modules as in version 2 from module `start`; the host asks again from `start + n` until it has `total`. The same data
/// as the DIGIKIT menu's BOOT page, for a host that has no debug module to read the log from.
pub(crate) unsafe fn cmd_loads(seq: u32, body: *const u8, blen: usize) -> i32 {
    if blen >= 1 {
        let room = dkrt_abi::command::REPLY_BODY_MAX - 1;
        let page = core::slice::from_raw_parts_mut(rbody().add(1), room);
        let at = boot::loads_page(*body as usize, page);
        return reply(CMD_LOADS, seq, OK, at);
    }
    let rb = core::slice::from_raw_parts_mut(
        rbody().add(1),
        dkrt_abi::state::loads_len(dkrt_sdk::SEL_V1_PATHS),
    );
    let at = boot::loads(rb);
    reply(CMD_LOADS, seq, OK, at)
}

pub(crate) unsafe fn h_modules(seq: u32, _buf: *mut u8, body: *const u8, blen: usize) -> i32 {
    cmd_modules(seq, body, blen)
}
pub(crate) unsafe fn h_loads(seq: u32, _buf: *mut u8, body: *const u8, blen: usize) -> i32 {
    cmd_loads(seq, body, blen)
}
// ---- commands that modules register (dk_host_register) ------------------------------------------------------------------

/// Registered ranges at most (a module takes one per command group: digikit/remote 2, digikit/probe 1).
pub(crate) const SVC_MAX: usize = 8;

#[derive(Clone, Copy)]
pub(crate) struct Svc {
    pub(crate) first: u8,
    pub(crate) last: u8,
    /// `dlog::current_source()` of the registering module (record index + 1); 0: the slot is free.
    pub(crate) owner: u8,
    pub(crate) h: Option<dkrt_sdk::HostCmdFn>,
}

pub(crate) static mut SVC: [Svc; SVC_MAX] = [Svc {
    first: 0,
    last: 0,
    owner: 0,
    h: None,
}; SVC_MAX];

pub(crate) fn svc() -> &'static mut [Svc; SVC_MAX] {
    unsafe { &mut *addr_of_mut!(SVC) }
}

/// Commands of each module record (owner - 1) whose handler runs now, on the MIDI task. A reload waits until the count is 0 before it frees the module's code
/// (`reload`); the one writer is the MIDI task, which counts the command before the handler can be released.
static mut IN_FLIGHT: [u8; dkrt_abi::REC_CEIL] = [0; dkrt_abi::REC_CEIL];
/// Slot `owner - 1`: the module is being reloaded; its commands are refused with `E_BUSY` while the ones in flight finish. A byte store is one instruction, so a read of
/// another slot never sees it half done and the set needs no read-modify-write of a shared word; the mask in `set_draining` orders it against the command lookup.
static mut DRAINING: [bool; dkrt_abi::REC_CEIL] = [false; dkrt_abi::REC_CEIL];

/// Test only: every module takes commands and none is in flight.
#[cfg(test)]
pub(crate) unsafe fn test_reset_gates() {
    *addr_of_mut!(IN_FLIGHT) = [0; dkrt_abi::REC_CEIL];
    *addr_of_mut!(DRAINING) = [false; dkrt_abi::REC_CEIL];
}

/// Refuse (`on`) or accept again the commands of the module whose source index is `owner`.
pub(crate) unsafe fn set_draining(owner: u8, on: bool) {
    #[cfg(test)]
    crate::test_lock::assert_held("the module command gates");
    if owner == 0 || owner as usize > dkrt_abi::REC_CEIL {
        return;
    }
    let sr = crate::package::resident::platform::irq_mask();
    core::ptr::write_volatile(&mut (*addr_of_mut!(DRAINING))[owner as usize - 1], on);
    crate::package::resident::platform::irq_restore(sr);
}

pub(crate) unsafe fn is_draining(rec: usize) -> bool {
    rec < dkrt_abi::REC_CEIL && core::ptr::read_volatile(&(*addr_of!(DRAINING))[rec])
}

/// The handler of command `cmd` and its owner, with the command counted as in flight for that owner: the lookup and the count are one step under the interrupt mask,
/// so a module that is torn down either is not found or is counted. `Ok(None)`: no module registered the command; `Err(())`: its module is being reloaded
/// (`set_draining`). Pair a found handler with `end_cmd`.
pub(crate) unsafe fn begin_cmd(cmd: u8) -> Result<Option<(dkrt_sdk::HostCmdFn, u8)>, ()> {
    let sr = crate::package::resident::platform::irq_mask();
    let found = service_of(cmd).and_then(|s| s.h.map(|h| (h, s.owner)));
    let mut r = Ok(found);
    if let Some((_, owner)) = found {
        if owner != 255 && owner > 0 {
            if is_draining(owner as usize - 1) {
                r = Err(());
            } else {
                let c = &mut (*addr_of_mut!(IN_FLIGHT))[owner as usize - 1];
                *c = c.saturating_add(1);
            }
        }
    }
    crate::package::resident::platform::irq_restore(sr);
    r
}

/// The handler returned: the command of `owner` is no longer in flight.
pub(crate) unsafe fn end_cmd(owner: u8) {
    if owner != 255 && owner > 0 {
        // masked like `begin_cmd`: the count is a read-modify-write, and the task that reads it can interrupt this one
        let sr = crate::package::resident::platform::irq_mask();
        let c = &mut (*addr_of_mut!(IN_FLIGHT))[owner as usize - 1];
        *c = c.saturating_sub(1);
        crate::package::resident::platform::irq_restore(sr);
    }
}

/// Host tests: `n` commands of `owner` are in flight.
#[cfg(test)]
pub(crate) unsafe fn test_set_in_flight(owner: u8, n: u8) {
    (*addr_of_mut!(IN_FLIGHT))[owner as usize - 1] = n;
}

/// Commands of the module whose source index is `owner` that are in flight.
pub(crate) unsafe fn in_flight(owner: u8) -> u8 {
    if owner == 0 || owner as usize > dkrt_abi::REC_CEIL {
        return 0;
    }
    core::ptr::read_volatile(addr_of!(IN_FLIGHT[owner as usize - 1]))
}

/// The handler of a registered command.
pub(crate) fn service(cmd: u8) -> Option<dkrt_sdk::HostCmdFn> {
    service_of(cmd).and_then(|s| s.h)
}

pub(crate) fn service_of(cmd: u8) -> Option<&'static Svc> {
    let t = svc();
    let mut i = 0;
    while i < SVC_MAX {
        if t[i].owner != 0 && cmd >= t[i].first && cmd <= t[i].last {
            return Some(&t[i]);
        }
        i += 1;
    }
    None
}

/// `dk_host_register`: `E_CMD_RANGE` when the range is empty, outside every reserved range, over a registered one, or there is no free
/// slot; `E_CONTEXT` when a service calls it (a command's owner is a module record); else 0.
pub unsafe fn host_register(first: u32, count: u32, handler: Option<dkrt_sdk::HostCmdFn>) -> i32 {
    if handler.is_none()
        || count == 0
        || first == 0
        || first > 0xff
        || count > 0xff
        || first + count - 1 > 0xff
    {
        return E_CMD_RANGE as i32;
    }
    let (lo, hi) = (first as u8, (first + count - 1) as u8);
    let mut reserved = false;
    let mut i = 0;
    while i < RANGES.len() {
        if lo >= RANGES[i].0 && hi <= RANGES[i].1 {
            reserved = true;
        }
        i += 1;
    }
    if !reserved {
        return E_CMD_RANGE as i32;
    }
    let t = svc();
    let mut free = SVC_MAX;
    i = 0;
    while i < SVC_MAX {
        if t[i].owner == 0 {
            free = i;
        } else if lo <= t[i].last && t[i].first <= hi {
            return E_CMD_RANGE as i32;
        }
        i += 1;
    }
    if free == SVC_MAX {
        return E_CMD_RANGE as i32;
    }
    // a registration outside a module's init (owner 0) is kept under owner 255: nothing releases it
    let owner = dlog::current_source();
    // a service's record is past the counts of commands in flight (`IN_FLIGHT`)
    if owner != 255 && owner as usize > dkrt_abi::REC_CEIL {
        return dkrt_sdk::E_CONTEXT;
    }
    t[free] = Svc {
        first: lo,
        last: hi,
        owner: if owner == 0 { 255 } else { owner },
        h: handler,
    };
    OK
}

/// The module whose source index is `owner` was taken down: release its ranges.
pub unsafe fn release_cmds(owner: u8) {
    set_draining(owner, false);
    let t = svc();
    let mut i = 0;
    while i < SVC_MAX {
        if t[i].owner == owner {
            t[i] = Svc {
                first: 0,
                last: 0,
                owner: 0,
                h: None,
            };
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests;
