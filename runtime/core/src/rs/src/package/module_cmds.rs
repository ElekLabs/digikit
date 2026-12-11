//! The upload commands about modules: MODULES, LOADS and SELECT, and the commands that modules register (`dk_host_register`).

use crate::package::modules_request::{ModulesRequest, KIND_MODULE, KIND_SERVICE};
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
    let room = dkrt_abi::command::REPLY_BODY_MAX - 1;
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
    reply(CMD_MODULES, seq, OK, at)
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

/// Refuse (`on`) or accept again the commands of the module whose source index is `owner`.
pub(crate) unsafe fn set_draining(owner: u8, on: bool) {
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
/// slot; else 0.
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
mod tests {
    /// Section tests: the encoder of the MODULES reply over the fake table of two services (`handlers::tests`: service 1 has two words for every consumer, service 2 one word for
    /// consumer 3 and none for the others).
    mod sections {
        use super::*;
        use crate::package::handlers::tests::two;
        use dkrt_abi::provider::name_hash;

        fn put(owner: u8, room: usize) -> Option<std::vec::Vec<u8>> {
            let mut buf = [0xeeu8; 64];
            let n = unsafe { put_sections(&two(), owner, &mut buf[..room]) }?;
            Some(buf[..n].to_vec())
        }

        fn section(name: &str, words: &[u32]) -> std::vec::Vec<u8> {
            let mut v = name_hash(name).to_be_bytes().to_vec();
            v.push(words.len() as u8);
            for w in words {
                v.extend_from_slice(&w.to_be_bytes());
            }
            v
        }

        #[test]
        fn a_service_with_words_for_the_record_gives_a_section_and_a_silent_one_gives_none() {
            let _g = crate::test_lock::LOCK
                .lock_with_package()
                .unwrap_or_else(|e| e.into_inner());
            // consumer 1: only service 1 has words
            let mut want = std::vec![1u8];
            want.extend(section("fake1", &[0x1101, 2]));
            assert_eq!(put(1, 64), Some(want));
            // consumer 3: both, in table order
            let mut want = std::vec![2u8];
            want.extend(section("fake1", &[0x1103, 6]));
            want.extend(section("fake2", &[0x2203]));
            assert_eq!(put(3, 64), Some(want));
        }

        #[test]
        fn a_service_that_wants_more_words_than_the_limit_gives_no_section_and_is_counted() {
            use crate::package::handlers::tests::{set_describe, LOCK};
            let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
            let limit = dkrt_abi::DESCRIBE_WORDS;
            let at_limit = std::vec![7u32; limit];
            let over = std::vec![7u32; limit + 1];
            let put_big = || {
                let mut buf = [0u8; 256];
                let n = unsafe { put_sections(&two(), 3, &mut buf) }.unwrap();
                buf[..n].to_vec()
            };
            // service 1 writes exactly the limit (kept whole); service 2 writes one word more (no section)
            set_describe(Some(&[(1, 3, &at_limit), (2, 3, &over)]));
            let before = describe_refused();
            let mut want = std::vec![1u8];
            want.extend(section("fake1", &at_limit));
            assert_eq!(put_big(), want);
            assert_eq!(
                describe_refused(),
                before + 1,
                "the refused section is counted"
            );
            // far past the limit it is refused the same way, never cut to the limit
            let way_over = std::vec![7u32; limit + 40];
            set_describe(Some(&[(1, 3, &way_over), (2, 3, &[5])]));
            let mut want = std::vec![1u8];
            want.extend(section("fake2", &[5]));
            assert_eq!(put_big(), want);
            assert_eq!(describe_refused(), before + 2);
            set_describe(None);
        }

        #[test]
        fn sections_that_do_not_fit_are_refused_whole() {
            let _g = crate::test_lock::LOCK
                .lock_with_package()
                .unwrap_or_else(|e| e.into_inner());
            // consumer 3 needs 1 + (4 + 1 + 8) + (4 + 1 + 4) = 23 bytes
            assert_eq!(put(3, 23).map(|v| v.len()), Some(23));
            assert_eq!(
                put(3, 22),
                None,
                "the second section is cut: none of the record is written"
            );
            assert_eq!(put(1, 14).map(|v| v.len()), Some(14));
            assert_eq!(put(1, 13), None);
            assert_eq!(put(1, 0), None, "no room for the count");
        }
    }

    /// The machines service itself (the crate of the packed file, over the table that `machines_row` builds), through the encoder: a module that owns a voice row has the machines
    /// section of five words, one that owns nothing has none. The host runs no ColdFire code and loads no DSP, so no module registers a machine or a voice row here (the assembly tests
    /// cannot show it): the voice row mask is set as a DSP load would.
    #[test]
    fn the_machines_service_gives_a_section_to_a_module_with_a_voice_row_and_none_to_one_without() {
        use crate::package::fixture_provider::table;
        let _g = crate::test_lock::LOCK
            .lock_with_package()
            .unwrap_or_else(|e| e.into_inner());
        let t = unsafe {
            table(std::vec![
                crate::package::handlers::test_seams::machines_row()
                    .resolve()
                    .unwrap()
            ])
        };
        unsafe {
            crate::package::handlers::test_seams::set_voice_rows(0, Some(0b1));
            let sections = |owner: u8| {
                let mut buf = [0u8; 128];
                let n = put_sections(&t, owner, &mut buf).unwrap();
                buf[..n].to_vec()
            };
            let with = sections(1);
            assert_eq!(
                with[0], 1,
                "one section for the module with a voice row: {with:x?}"
            );
            assert_eq!(
                with[1..5],
                dkrt_abi::provider::name_hash("machines").to_be_bytes(),
                "it is the machines section"
            );
            assert_eq!(with[5], 5, "five words");
            assert_eq!(
                u32::from_be_bytes(with[6..10].try_into().unwrap()),
                0b1,
                "the first is the voice rows of the module"
            );
            assert_eq!(sections(2), [0], "a module with nothing has no section");
            crate::package::handlers::test_seams::set_voice_rows(0, None);
        }
    }

    /// The reply the host decoders read: `tests/fixtures/protocol/modules-reply.json` holds the bytes of two records (the `machines` service has five words for the first, the
    /// `fx` service two for the second, and each is silent for the other record) and what a host reads from them; the TypeScript and Python decoders test against the same file.
    /// `UPDATE_GOLDENS=1` writes it again.
    mod fixture {
        use super::*;
        use crate::package::fixture_provider::table;
        use crate::package::handlers::tests::{fake, set_describe, KINDS_1, KINDS_2, LOCK};
        use dkrt_abi::provider::name_hash;

        const MACHINES: [u32; 5] = [0b101, 3, 2 | 1 << 8, 0x1e10, 0];
        const FX: [u32; 2] = [0x13_1200, 0x11_1101];

        fn record(index: u8, name: &str, base: u32) -> Fixed {
            let mut n = [0u8; 32];
            n[..name.len()].copy_from_slice(name.as_bytes());
            Fixed {
                index,
                kind: None,
                name: n,
                version: 0x0001_0203,
                needs: 0x000b_0400,
                token: if index == 0 { 0 } else { 7 },
                cf_base: base,
                cf_size: 0x1000,
                dsp_off: 0x40 * index as u32,
                dsp_len: 0x200,
            }
        }

        fn reply() -> std::vec::Vec<u8> {
            let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
            set_describe(Some(&[(1, 1, &MACHINES), (2, 2, &FX)]));
            let t = table(std::vec![
                fake::<1>("machines", &KINDS_1),
                fake::<2>("fx", &KINDS_2)
            ]);
            let mut body = std::vec::Vec::new();
            for w in [1000u32, 500, 2000, 1500] {
                body.extend_from_slice(&w.to_be_bytes());
            }
            body.extend_from_slice(&[2, 2]);
            for r in [
                record(0, "sine", 0x4000_0000),
                record(1, "gain", 0x4000_2000),
            ] {
                let mut buf = [0u8; 200];
                let n = unsafe { put_record(&t, &r, &mut buf) }.unwrap();
                body.extend_from_slice(&buf[..n]);
            }
            set_describe(None);
            body
        }

        fn hex(b: &[u8]) -> String {
            b.iter().map(|x| std::format!("{x:02x}")).collect()
        }

        fn json(body: &[u8]) -> String {
            let (m, f) = (
                std::format!("{:08x}", name_hash("machines")),
                std::format!("{:08x}", name_hash("fx")),
            );
            let words = |w: &[u32]| {
                w.iter()
                    .map(|x| x.to_string())
                    .collect::<std::vec::Vec<_>>()
                    .join(", ")
            };
            std::format!(
                "{{\n  \"hex\": \"{}\",\n  \"total\": 2,\n  \"modules\": [\n    {{\"index\": 0, \"name\": \"sine\", \"version\": 66051, \"needs\": 721920, \"uiInstance\": null, \"cf_base\": 1073741824, \"cf_size\": 4096, \"dsp_off\": 0, \"dsp_len\": 512,\n     \"sections\": {{\"{m}\": [{}]}},\n     \"rows\": 5, \"types\": [16, 30], \"faults\": 3, \"guard_off\": true, \"effects\": []}},\n    {{\"index\": 1, \"name\": \"gain\", \"version\": 66051, \"needs\": 721920, \"uiInstance\": 7, \"cf_base\": 1073750016, \"cf_size\": 4096, \"dsp_off\": 64, \"dsp_len\": 512,\n     \"sections\": {{\"{f}\": [{}]}},\n     \"rows\": 0, \"types\": [], \"faults\": 0, \"guard_off\": false,\n     \"effects\": [{{\"row\": 0, \"running\": 2, \"saved\": 1, \"allowed\": 3, \"dflt\": 1}}, {{\"row\": 1, \"running\": 1, \"saved\": 1, \"allowed\": 1, \"dflt\": 1}}]}}\n  ]\n}}\n",
                hex(body),
                words(&MACHINES),
                words(&FX),
            )
        }

        #[test]
        fn the_reply_bytes_are_the_fixture_the_host_decoders_read() {
            let body = reply();
            // layout: 18 bytes of header, then each record: 61 fixed bytes, `u8 n_sections`, `u32 hash, u8 n, n words` per section
            assert_eq!(
                body.len(),
                18 + (61 + 1 + 4 + 1 + 20) + (61 + 1 + 4 + 1 + 8)
            );
            assert_eq!(&body[16..18], [2, 2], "total, n");
            assert_eq!(body[18 + 61], 1, "one section for the first record");
            assert_eq!(&body[18 + 62..18 + 66], name_hash("machines").to_be_bytes());
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../../tests/fixtures/protocol/modules-reply.json");
            let want = json(&body);
            if std::env::var_os("UPDATE_GOLDENS").is_some() {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &want).unwrap();
            }
            assert_eq!(
                std::fs::read_to_string(&path).expect(
                    "tests/fixtures/protocol/modules-reply.json (UPDATE_GOLDENS=1 writes it)"
                ),
                want
            );
        }

        fn service(index: u8, name: &str, version: u32, hash: u32, base: u32) -> Fixed {
            let mut f = record(index, name, base);
            f.version = version;
            f.needs = 0;
            f.token = hash;
            f.dsp_off = 0;
            f.dsp_len = 0;
            f
        }

        /// A reply asked with the services flag: one module record, then two service records (the machines service and the lfo service) of index `SERVICE_RECORD_BASE` and up, the
        /// hash of the file where a module has its Workbench token, and no sections. `tests/fixtures/protocol/modules-reply-services.json`, read by the TypeScript and Python decoders.
        #[test]
        fn the_services_reply_bytes_are_the_fixture_the_host_decoders_read() {
            let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
            set_describe(Some(&[]));
            let t = table(std::vec![]);
            let mut body = std::vec::Vec::new();
            for w in [1000u32, 500, 2000, 1500] {
                body.extend_from_slice(&w.to_be_bytes());
            }
            body.extend_from_slice(&[3, 3]);
            let mut buf = [0u8; 200];
            let n = unsafe { put_record(&t, &record(0, "sine", 0x4000_0000), &mut buf) }.unwrap();
            body.extend_from_slice(&buf[..n]);
            let m = dkheader::SERVICE_RECORD_BASE as u8;
            for f in [
                service(m, "machines", 0x0002_0000, 0xdead_beef, 0x4001_0000),
                service(m + 3, "lfo", 0x0001_0001, 0x0000_00a5, 0x4002_0000),
            ] {
                let n = put_service_record(&f, &mut buf).unwrap();
                body.extend_from_slice(&buf[..n]);
            }
            set_describe(None);
            assert_eq!(
                body.len(),
                18 + (61 + 1) * 3,
                "no section on a service record"
            );
            let service_json = |i: u8, name: &str, version: u32, hash: u32, base: u32| {
                std::format!(
                    "{{\"index\": {i}, \"name\": \"{name}\", \"version\": {version}, \"hash\": \"{hash:08x}\", \"cf_base\": {base}, \"cf_size\": 4096}}"
                )
            };
            let want = std::format!(
                "{{\n  \"hex\": \"{}\",\n  \"total\": 3,\n  \"modules\": [\"sine\"],\n  \"services\": [\n    {},\n    {}\n  ]\n}}\n",
                hex(&body),
                service_json(m, "machines", 0x0002_0000, 0xdead_beef, 0x4001_0000),
                service_json(m + 3, "lfo", 0x0001_0001, 0xa5, 0x4002_0000),
            );
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../../tests/fixtures/protocol/modules-reply-services.json");
            if std::env::var_os("UPDATE_GOLDENS").is_some() {
                std::fs::write(&path, &want).unwrap();
            }
            assert_eq!(
                std::fs::read_to_string(&path).expect(
                    "tests/fixtures/protocol/modules-reply-services.json (UPDATE_GOLDENS=1 writes it)"
                ),
                want
            );
        }

        /// A reply asked in the kinds form: two module records (record 0 and record 12, past the old form's eight) and two services, each with its kind byte after the index, the index
        /// the record number (a service at `PROVIDER_BASE` and up). `tests/fixtures/protocol/modules-reply-kinds.json`, read by the TypeScript and Python decoders.
        #[test]
        fn the_kinds_reply_bytes_are_the_fixture_the_host_decoders_read() {
            let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
            set_describe(Some(&[(1, 1, &MACHINES)]));
            let t = table(std::vec![fake::<1>("machines", &KINDS_1)]);
            let mut body = std::vec::Vec::new();
            for w in [1000u32, 500, 2000, 1500] {
                body.extend_from_slice(&w.to_be_bytes());
            }
            body.extend_from_slice(&[4, 4]);
            let mut buf = [0u8; 200];
            for (rec, name, base) in [(0u8, "sine", 0x4000_0000), (12, "wide", 0x4000_2000)] {
                let mut f = record(rec, name, base);
                f.kind = Some(KIND_MODULE);
                let n = unsafe { put_record(&t, &f, &mut buf) }.unwrap();
                body.extend_from_slice(&buf[..n]);
            }
            let m = dkrt_abi::PROVIDER_BASE as u8;
            for f in [
                service(m, "machines", 0x0002_0000, 0xdead_beef, 0x4001_0000),
                service(m + 3, "lfo", 0x0001_0001, 0x0000_00a5, 0x4002_0000),
            ] {
                let mut f = f;
                f.kind = Some(KIND_SERVICE);
                let n = put_service_record(&f, &mut buf).unwrap();
                body.extend_from_slice(&buf[..n]);
            }
            set_describe(None);
            assert_eq!(
                body.len(),
                18 + (62 + 1 + 4 + 1 + 20) + (62 + 1) + (62 + 1) * 2,
                "a kind byte in every record; the sections only on the first"
            );
            assert_eq!(&body[18..20], [0, KIND_MODULE]);
            assert_eq!(&body[18 + 26 + 62..18 + 26 + 64], [12, KIND_MODULE]);
            let service_json = |i: u8, name: &str, version: u32, hash: u32, base: u32| {
                std::format!(
                    "{{\"index\": {i}, \"name\": \"{name}\", \"version\": {version}, \"hash\": \"{hash:08x}\", \"cf_base\": {base}, \"cf_size\": 4096}}"
                )
            };
            let want = std::format!(
                "{{\n  \"hex\": \"{}\",\n  \"total\": 4,\n  \"modules\": [\"sine\", \"wide\"],\n  \"services\": [\n    {},\n    {}\n  ]\n}}\n",
                hex(&body),
                service_json(m, "machines", 0x0002_0000, 0xdead_beef, 0x4001_0000),
                service_json(m + 3, "lfo", 0x0001_0001, 0xa5, 0x4002_0000),
            );
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../../tests/fixtures/protocol/modules-reply-kinds.json");
            if std::env::var_os("UPDATE_GOLDENS").is_some() {
                std::fs::write(&path, &want).unwrap();
            }
            assert_eq!(
                std::fs::read_to_string(&path).expect(
                    "tests/fixtures/protocol/modules-reply-kinds.json (UPDATE_GOLDENS=1 writes it)"
                ),
                want
            );
        }
    }
    use super::*;
    use crate::package::module_scope::ModuleScope;
    use crate::test_lock::LOCK;
    use crate::transport::{dkrt_midi_rx, pack, DKRT_UPLOAD_LAST, RBODY};
    use dkrt_sdk::E_BUSY;

    unsafe extern "C" fn answers_ok(
        _cmd: u32,
        _seq: u32,
        _body: *const u8,
        _len: u32,
        _out: *mut u8,
    ) -> i32 {
        0
    }

    /// One request of command `cmd` with no body, through the MIDI hook; the status the runtime replied with.
    unsafe fn ask(cmd: u8) -> i32 {
        let msg = [0xf0, 0x7d, 0x64, 0x6b, VERSION, cmd, 1, 0xf7];
        assert_eq!(dkrt_midi_rx(msg.as_ptr(), msg.len() as u32, 0), 1);
        DKRT_UPLOAD_LAST
    }

    #[test]
    fn a_command_of_a_module_that_is_being_reloaded_answers_busy_and_counts_nothing() {
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            // the runtime is initialised (the hook's `init_once` would set up the arena)
            crate::package::resident::state::st().magic = dkrt_abi::runtime_state::STATE_MAGIC;
            ModuleScope::run(0, dlog::PHASE_CALLBACK, || {
                assert_eq!(host_register(0x38, 1, Some(answers_ok)), OK);
            });
            assert_eq!(ask(0x38), OK, "it runs when the module is not draining");
            assert_eq!(in_flight(1), 0, "and is not in flight once it returned");
            set_draining(1, true);
            assert_eq!(
                ask(0x38),
                E_BUSY,
                "its module is draining: the host asks again"
            );
            assert_eq!(in_flight(1), 0);
            set_draining(1, false);
            assert_eq!(ask(0x38), OK);
            release_cmds(1);
            assert_eq!(ask(0x38), E_PROTO, "released: nobody registered it");
        }
    }

    /// What the device test `modules-capacity` showed on the firmware: MODULES pages by the start index (the records from `start` on), `total` stays the number of loaded
    /// modules, and a start past the last record gives none.
    #[test]
    fn modules_pages_by_start_index_and_the_total_stays_the_loaded_count() {
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            crate::package::resident::state::st().magic = dkrt_abi::runtime_state::STATE_MAGIC;
            let used: Vec<u32> = (0..dkrt_abi::REC_CEIL)
                .map(|i| crate::package::records::module(i).used)
                .collect();
            for i in 0..dkrt_abi::REC_CEIL {
                crate::package::records::test_module(i).used = u32::from(i < 3);
            }
            let page = |start: u8| {
                let mut msg = [
                    0xf0,
                    0x7d,
                    0x64,
                    0x6b,
                    VERSION,
                    CMD_MODULES as u8,
                    1,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                ];
                let n = pack([start].as_ptr(), 1, msg.as_mut_ptr().add(7));
                msg[7 + n] = 0xf7;
                assert_eq!(dkrt_midi_rx(msg.as_ptr(), 8 + n as u32, 0), 1);
                let rb = (addr_of!(RBODY) as *const u8).add(1);
                (*rb.add(16), *rb.add(17), *rb.add(18))
            };
            assert_eq!(page(0), (3, 3, 0), "from the first record");
            assert_eq!(page(1), (3, 2, 1), "from record 1: the two after it");
            assert_eq!(
                (page(9).0, page(9).1),
                (3, 0),
                "past the end: no record, the total stays"
            );
            for (i, u) in used.into_iter().enumerate() {
                crate::package::records::test_module(i).used = u;
            }
        }
    }

    /// MODULES with the services flag lists the services that are loaded, needed by a module or not, after the modules and counts them in `total`; without the flag the reply is the
    /// modules' alone. The record carries the loader's record index, the service's name and version and the hash of the file it was loaded from.
    #[test]
    fn modules_with_the_flag_lists_the_running_services_after_the_modules() {
        use crate::package::records;
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            // the loader tests leave provider records behind (each starts from `reset`): this one counts the running services, so it starts with none
            records::reset();
            crate::package::resident::state::st().magic = dkrt_abi::runtime_state::STATE_MAGIC;
            let used: Vec<u32> = (0..dkrt_abi::REC_CEIL)
                .map(|i| crate::package::records::module(i).used)
                .collect();
            for i in 0..dkrt_abi::REC_CEIL {
                crate::package::records::test_module(i).used = u32::from(i < 1);
            }
            let first = dkrt_abi::PROVIDER_BASE;
            let svc = records::test_module(first + 2);
            svc.used = 1;
            svc.name = [0; 32];
            svc.name[..3].copy_from_slice(b"lfo");
            svc.version = 0x0001_0001;
            records::set_hash(first + 2, 0xa5a5_0001);
            let ask = |body: &[u8]| {
                let mut msg = [
                    0xf0,
                    0x7d,
                    0x64,
                    0x6b,
                    VERSION,
                    CMD_MODULES as u8,
                    1,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                ];
                let n = pack(body.as_ptr(), body.len(), msg.as_mut_ptr().add(7));
                msg[7 + n] = 0xf7;
                assert_eq!(dkrt_midi_rx(msg.as_ptr(), 8 + n as u32, 0), 1);
                let rb =
                    core::slice::from_raw_parts((addr_of!(RBODY) as *const u8).add(1), 18 + 62 * 2);
                rb.to_vec()
            };
            let plain = ask(&[0]);
            assert_eq!(
                (plain[16], plain[17]),
                (1, 1),
                "without the flag: the module only"
            );
            let all = ask(&[0, 1]);
            assert_eq!(
                (all[16], all[17]),
                (2, 2),
                "with the flag: the module and the service, both counted"
            );
            let rec = &all[18 + 62..];
            assert_eq!(
                rec[0] as usize,
                dkheader::SERVICE_RECORD_BASE as usize + 2,
                "the old form's index: the base and the slot"
            );
            assert_eq!(&rec[1..4], b"lfo");
            assert_eq!(
                u32::from_be_bytes(rec[33..37].try_into().unwrap()),
                0x0001_0001
            );
            assert_eq!(
                u32::from_be_bytes(rec[41..45].try_into().unwrap()),
                0xa5a5_0001,
                "the file hash"
            );
            assert_eq!(rec[61], 0, "no sections");
            let from = ask(&[dkheader::SERVICE_RECORD_BASE as u8, 1]);
            assert_eq!(
                (from[16], from[17]),
                (2, 1),
                "paging from the services' range"
            );
            // the kinds form: the record number is the index and the kind follows it
            let kinds = ask(&[0, 3]);
            assert_eq!((kinds[16], kinds[17]), (2, 2));
            let rec = &kinds[18 + 63..];
            assert_eq!((rec[0] as usize, rec[1]), (first + 2, KIND_SERVICE));
            assert_eq!(&rec[2..5], b"lfo");
            assert_eq!(&kinds[18..20], [0, KIND_MODULE]);
            *records::test_module(first + 2) = core::mem::zeroed();
            for (i, u) in used.into_iter().enumerate() {
                crate::package::records::test_module(i).used = u;
            }
        }
    }

    /// The module limit is `REC_CEIL`: with twelve modules loaded the old form shows the first eight (and counts only those), and the kinds form shows all twelve by record number,
    /// paged by `start`, with the services after them.
    #[test]
    fn the_kinds_form_lists_the_modules_past_the_eighth_and_the_old_form_stays_at_eight() {
        use crate::package::records;
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            records::reset();
            crate::package::resident::state::st().magic = dkrt_abi::runtime_state::STATE_MAGIC;
            let used: Vec<u32> = (0..dkrt_abi::REC_CEIL)
                .map(|i| crate::package::records::module(i).used)
                .collect();
            for i in 0..dkrt_abi::REC_CEIL {
                crate::package::records::test_module(i).used = u32::from(i < 12);
            }
            let svc = records::test_module(dkrt_abi::PROVIDER_BASE);
            svc.used = 1;
            svc.name[..3].copy_from_slice(b"lfo");
            let ask = |body: &[u8]| {
                let mut msg = [0u8; 20];
                msg[..7].copy_from_slice(&[0xf0, 0x7d, 0x64, 0x6b, VERSION, CMD_MODULES as u8, 1]);
                let n = pack(body.as_ptr(), body.len(), msg.as_mut_ptr().add(7));
                msg[7 + n] = 0xf7;
                assert_eq!(dkrt_midi_rx(msg.as_ptr(), 8 + n as u32, 0), 1);
                let rb = core::slice::from_raw_parts((addr_of!(RBODY) as *const u8).add(1), 879);
                rb.to_vec()
            };
            // the record indices of a reply: the fixed part is 62 bytes with the kind, and every record here has no section but the service's one byte
            let indices = |reply: &[u8], kinds: bool| {
                let (mut at, mut out) = (18usize, std::vec::Vec::new());
                for _ in 0..reply[17] {
                    out.push(reply[at] as usize);
                    at += RECORD_FIXED + usize::from(kinds) + 1;
                }
                out
            };
            let old = ask(&[0, 1]);
            assert_eq!((old[16], old[17]), (9, 9), "eight modules and the service");
            assert_eq!(
                indices(&old, false),
                (0..8)
                    .chain([dkheader::SERVICE_RECORD_BASE as usize])
                    .collect::<Vec<_>>()
            );
            let all = ask(&[0, 3]);
            assert_eq!(
                (all[16], all[17]),
                (13, 13),
                "twelve modules and the service"
            );
            assert_eq!(
                indices(&all, true),
                (0..12).chain([dkrt_abi::PROVIDER_BASE]).collect::<Vec<_>>()
            );
            let tail = ask(&[10, 3]);
            assert_eq!(
                (tail[16], tail[17], indices(&tail, true)),
                (13, 3, std::vec![10, 11, dkrt_abi::PROVIDER_BASE]),
                "a page from record 10: the total stays"
            );
            let modules_only = ask(&[0, 2]);
            assert_eq!((modules_only[16], modules_only[17]), (12, 12));
            *records::test_module(dkrt_abi::PROVIDER_BASE) = core::mem::zeroed();
            for (i, u) in used.into_iter().enumerate() {
                crate::package::records::test_module(i).used = u;
            }
        }
    }

    unsafe extern "C" fn answers_77(
        _cmd: u32,
        _seq: u32,
        _body: *const u8,
        _len: u32,
        _out: *mut u8,
    ) -> i32 {
        -77
    }

    /// What the device test `service-commands` showed on the firmware: a range is refused when it is empty, outside every reserved range, over a registered one (or has no
    /// handler); a handler's own status reaches the host; a command nobody registered is E_PROTO.
    #[test]
    fn a_range_that_is_empty_unreserved_or_taken_is_refused_and_the_handlers_status_is_the_reply() {
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            crate::package::resident::state::st().magic = dkrt_abi::runtime_state::STATE_MAGIC;
            ModuleScope::run(0, dlog::PHASE_CALLBACK, || {
                let range = E_CMD_RANGE as i32;
                assert_eq!(host_register(0x38, 0, Some(answers_ok)), range, "empty");
                assert_eq!(host_register(0x38, 1, None), range, "no handler");
                assert_eq!(
                    host_register(0x40, 1, Some(answers_ok)),
                    range,
                    "outside every reserved range"
                );
                assert_eq!(
                    host_register(0x3d, 2, Some(answers_ok)),
                    range,
                    "across the end of a reserved range"
                );
                assert_eq!(host_register(0x38, 1, Some(answers_77)), OK);
                assert_eq!(
                    host_register(0x38, 1, Some(answers_ok)),
                    range,
                    "over a registered one"
                );
                assert_eq!(ask(0x38), -77, "the handler's own status");
                assert_eq!(
                    ask(0x39),
                    E_PROTO,
                    "inside the reserved range but not registered"
                );
            });
            release_cmds(1);
        }
    }
}
