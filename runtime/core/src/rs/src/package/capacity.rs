//! `dkrt_capacity`: the pools of the CAPACITY command and the DIGIKIT menu's MEMORY page (docs/plans/extensibility.md section 6.4). One entry per pool: first the core pools
//! (`[[core_pool]]` of sdk/sdk.toml) from the runtime's own figures, then every other pool of the resource ledger, the platform pools and the pools of each loaded service, from the ledger.
//! The core pools `core.arena` and `core.dsp_cost` are also ledger pools; the runtime's figures (the arena's free blocks, the load) answer for them.

use crate::package::dsp;
use crate::package::lifecycle::{pool_row_at, pool_shape_at, service_up};
use crate::package::resident::platform::{device, PLATFORM};
use crate::package::resident::state::{init_once, st};
use crate::package::resident::{arena, boot, store};
use crate::package::settings::settings;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::plan::{CORE, POOL_ARENA, POOL_DSP_COST};
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::REC_CEIL;
use dkrt_fit::ledger::PoolReport;
use dkrt_sdk::proto::*;
use dkrt_sdk::{DkrtPool, STAGE_BYTES};

/// The figures of one pool: limit, used units and the largest free piece (0 where a largest piece has no meaning).
type Figures = (u32, u32, u32);

/// The HEAP row of this device: the heap's bytes in all, what is taken and the largest free block, as the latest heap walk of the health report left them in the boot record
/// (the capacity report never walks the heap itself: the watch's snapshots do, every fourth). Limit 0, so the row hidden, on a static device and before the first walk.
unsafe fn heap_row() -> Figures {
    let b = boot::info();
    if b.memory_on_heap == 0 || b.heap_total == 0 {
        return (0, 0, 0);
    }
    (
        b.heap_total,
        b.heap_total.saturating_sub(b.heap_free),
        b.heap_largest,
    )
}

/// The entries of the sticky type map in use: the nonzero words of its settings key (none stored: 0).
unsafe fn map_used() -> u32 {
    let mut raw = [0u8; dkrt_sdk::sel::MAP_N * 4];
    let map = Owner::service(dkrt_sdk::sel::MAP_OWNER);
    if settings().get(map, dkrt_sdk::sel::MAP_KEY, &mut raw) != Ok(raw.len() as u32) {
        return 0;
    }
    raw.chunks_exact(4)
        .filter(|w| w.iter().any(|b| *b != 0))
        .count() as u32
}

/// The limits the module and selection pools report: the record ceilings of the runtime (`REC_CEIL`, `SEL_CEIL`: limit kind `internal`), not what a user meets first, which is the arena.
const fn ceilings() -> (u32, u32) {
    (REC_CEIL as u32, dkrt_sdk::SEL_CEIL as u32)
}

/// The core figures a page from `start` needs: the core pools lead the reply, so a page that starts after them puts none of them out and reads nothing (the store and settings
/// reads, the heap and the DSP load are the cost of `core_figures`). The rows before `start` are never written, so their figures are zero.
unsafe fn core_figures_from(start: usize) -> [Figures; CORE_POOLS.len()] {
    if start < CORE_POOLS.len() {
        core_figures()
    } else {
        [(0, 0, 0); CORE_POOLS.len()]
    }
}

/// The runtime's figures of the core pools, in the order of `CORE_POOLS`.
unsafe fn core_figures() -> [Figures; CORE_POOLS.len()] {
    let s = st();
    let (af, al) = arena::stats();
    let (df, dl) = dsp::area_stats();
    let area = dsp::area_bytes();
    let arena = arena::size();
    let mut mods = 0;
    let mut i = 0;
    while i < REC_CEIL {
        if crate::package::records::module(i).used != 0 {
            mods += 1;
        }
        i += 1;
    }
    let stage = STAGE_BYTES as u32;
    // the store: its area in KiB (0 when the card is too small for it), and what the headers say is used (a card with no header: nothing)
    let (st_total, st_used) = store::capacity();
    let (set_limit, set_used) = settings().capacity();
    // the DSP load: the headroom of the device profile; the load is the ledger's (the pool `core.dsp_cost`)
    let (dsp_used, dsp_top) = crate::package::lifecycle::dsp_load();
    let mut f = [(0, 0, 0); CORE_POOLS.len()];
    let (modules_limit, selection_limit) = ceilings();
    f[CORE_POOL_MODULES] = (modules_limit, mods, 0);
    f[CORE_POOL_SELECTION] = (selection_limit, boot::selected(), 0);
    f[CORE_POOL_ARENA] = (arena, arena - af, al);
    f[CORE_POOL_STAGE] = (stage, 0, stage);
    f[CORE_POOL_DSP_AREA] = (area, area - df, dl);
    f[CORE_POOL_DSP_COST] = (PLATFORM.dsp_headroom(), dsp_used, dsp_top);
    f[CORE_POOL_STORE] = (st_total, st_used, 0);
    f[CORE_POOL_SETTINGS] = (set_limit, set_used, 0);
    // the system package block, apart from the arena: its bytes and what the placed package takes of them
    f[CORE_POOL_PACKAGE] = (boot::info().package_block_bytes, s.package_bytes, 0);
    // the firmware heap: only on a device whose runtime memory comes from it
    f[CORE_POOL_HEAP] = heap_row();
    f[CORE_POOL_MAP_ENTRIES] = (dkrt_sdk::sel::MAP_N as u32, map_used(), 0);
    f
}

/// Whether a ledger pool is one the core table already reports: the arena and the DSP load are in both, and the runtime's figures answer for them.
fn in_core_table(owner: u32, row: &PoolReport) -> bool {
    let name = row.pool().name();
    owner == CORE && (name == POOL_ARENA || name == POOL_DSP_COST)
}

/// The entries `start`, `start + 1`, ... of the reply into `out`: the core pools (`core`), then the ledger pools `ledger_at(slot)` names, in slot order. Returns how many pools there
/// are in all and how many entries were written (at most `out.len()`).
fn page(
    core: &[Figures; CORE_POOLS.len()],
    ledger_at: impl Fn(usize) -> Option<(u32, PoolReport)>,
    start: usize,
    out: &mut [DkrtPool],
) -> (usize, usize) {
    let mut at = 0;
    let mut n = 0;
    let mut put = |at: usize, e: DkrtPool, n: &mut usize| {
        if at >= start && *n < out.len() {
            out[*n] = e;
            *n += 1;
        }
    };
    for (i, c) in CORE_POOLS.iter().enumerate() {
        let (limit, used, largest) = core[i];
        let e = DkrtPool {
            owner: CORE,
            name: c.0,
            limit,
            used,
            largest,
            limit_kind: c.1 as u32,
            label: if c.2 == [0; 4] { [0; 4] } else { c.2 },
        };
        put(at, e, &mut n);
        at += 1;
    }
    for slot in 0..dkrt_fit::ledger::MAX_POOLS {
        let Some((owner, row)) = ledger_at(slot) else {
            continue;
        };
        if in_core_table(owner, &row) {
            continue;
        }
        let e = DkrtPool {
            owner,
            name: row.pool().name(),
            limit: row.limit(),
            used: row.used(),
            largest: row.largest(),
            limit_kind: row.limit_kind() as u32,
            label: row.label(),
        };
        put(at, e, &mut n);
        at += 1;
    }
    (at, n)
}

/// The pools a fit of `entries` looks at, into `out`: the core pools of the memory rule, then every pool that an entry claims or that one of them draws from, with the
/// shape the ledger gives it. The pools the entries do not claim are left out, so the working set stays small on the UI task's stack. Returns how many were written, or
/// `E_PLAN_FIT` when `out` or the list of wanted pools is too small: a fit over part of the pools would give a wrong verdict, so nothing is dropped silently.
///
/// The wanted list holds each pool once and every pool is a ledger slot, so [`WANT_MAX`] (the ledger's `MAX_POOLS`, `POOL_MAX` of abi.toml) is the most it can need.
pub(crate) unsafe fn fit_pools(
    out: &mut [dkrt_fit::Pool],
    entries: &[dkrt_sdk::DkrtScan],
) -> Result<usize, i32> {
    fit_pools_of(&core_figures(), service_up, out, entries)
}

/// `fit_pools` over given core figures (the runtime's own are read in `fit_pools`).
unsafe fn fit_pools_of(
    core: &[Figures; CORE_POOLS.len()],
    up: impl Fn(u32) -> bool,
    out: &mut [dkrt_fit::Pool],
    entries: &[dkrt_sdk::DkrtScan],
) -> Result<usize, i32> {
    use dkrt_sdk::SCAN_CLAIMS;
    let mut n = 0;
    let mut full = false;
    let mut push = |row: DkrtPool, shape: dkrt_fit::Shape, n: &mut usize| {
        if out[..*n]
            .iter()
            .any(|p| p.row.owner == row.owner && p.row.name == row.name)
        {
            return;
        }
        if *n < out.len() {
            out[*n] = dkrt_fit::Pool { row, shape };
            *n += 1;
        } else {
            full = true;
        }
    };
    let core_row = |i: usize| DkrtPool {
        owner: CORE,
        name: CORE_POOLS[i].0,
        limit: core[i].0,
        used: core[i].1,
        largest: core[i].2,
        limit_kind: CORE_POOLS[i].1 as u32,
        label: CORE_POOLS[i].2,
    };
    for i in [
        CORE_POOL_MODULES,
        CORE_POOL_SELECTION,
        CORE_POOL_ARENA,
        CORE_POOL_STAGE,
        CORE_POOL_DSP_AREA,
        CORE_POOL_DSP_COST,
    ] {
        push(core_row(i), dkrt_fit::Shape::default(), &mut n);
    }
    // the pools a claim names, then the ones they draw from (the parent chain is short: the ledger allows one level of drawing, and four is the fit's own bound)
    let mut want = [(0u32, 0u32); WANT_MAX];
    let mut nw = 0;
    // a file that does not load claims nothing
    for e in entries {
        if e.flags & dkrt_sdk::SCAN_COMPAT == 0 {
            continue;
        }
        let k = (e.claims_n as usize).min(SCAN_CLAIMS);
        for c in &e.claims[..k] {
            let (owner, name) = if c.owner == dkheader::TABLE_ROWS_OWNER {
                (CORE, c.name ^ dkheader::TABLE_ROWS_OWNER)
            } else {
                (c.owner, c.name)
            };
            if !want[..nw].contains(&(owner, name)) {
                if nw == want.len() {
                    return Err(dkrt_sdk::E_PLAN_FIT);
                }
                want[nw] = (owner, name);
                nw += 1;
            }
        }
    }
    let mut at = 0;
    while at < nw {
        let (owner, name) = want[at];
        at += 1;
        let mut pool = DkrtPool {
            owner,
            name,
            limit: 0,
            used: 0,
            largest: 0,
            limit_kind: 0,
            label: [0; 4],
        };
        let mut shape = dkrt_fit::Shape::default();
        // a loaded service without the claimed pool keeps the limit 0: the loader refuses such a claim (`REFUSED NO SERVICE`). The pool of a service that is not up is
        // not judged: the service may come with the module
        let mut judged = up(owner);
        for slot in 0..dkrt_fit::ledger::MAX_POOLS {
            let Some((o, row)) = pool_row_at(slot) else {
                continue;
            };
            if o != owner || row.pool().name() != name || in_core_table(o, &row) {
                continue;
            }
            shape = pool_shape_at(slot).unwrap_or_default();
            pool.limit = row.limit();
            pool.used = row.used();
            pool.largest = row.largest();
            pool.limit_kind = row.limit_kind() as u32;
            pool.label = row.label();
            judged = true;
            break;
        }
        if !judged {
            continue;
        }
        push(pool, shape, &mut n);
        if shape.parent_name != 0 && !want[..nw].contains(&(shape.parent_owner, shape.parent_name))
        {
            if nw == want.len() {
                return Err(dkrt_sdk::E_PLAN_FIT);
            }
            want[nw] = (shape.parent_owner, shape.parent_name);
            nw += 1;
        }
    }
    if full {
        return Err(dkrt_sdk::E_PLAN_FIT);
    }
    Ok(n)
}

/// The most pools `fit_pools` wants at once: each pool is one ledger slot.
pub(crate) const WANT_MAX: usize = dkrt_fit::ledger::MAX_POOLS;

/// `dkrt_capacity(out, start, max)`: the entries of the CAPACITY command from number `start`, at most `max` of them; returns how many it wrote. The SysEx command and the
/// DIGIKIT menu's MEMORY page read the same figures; a caller that wants all of them asks again from `start + n` until it gets 0.
pub unsafe extern "C" fn dkrt_capacity(out: *mut DkrtPool, start: u32, max: u32) -> u32 {
    init_once();
    let core = core_figures_from(start as usize);
    let out = core::slice::from_raw_parts_mut(out, max as usize);
    page(&core, pool_row_at, start as usize, out).1 as u32
}

/// A big-endian u16 at `p`.
unsafe fn put16(p: *mut u8, v: usize) {
    *p = (v >> 8) as u8;
    *p.add(1) = v as u8;
}

/// The reply body at `rb`: `total`, `start`, the count and the entries; the bytes written.
unsafe fn encode(
    rb: *mut u8,
    total: usize,
    start: usize,
    entries: &[DkrtPool],
    voice_offset: i32,
) -> usize {
    put16(rb, total);
    put16(rb.add(2), start);
    put16(rb.add(4), entries.len());
    let mut at = 6usize;
    for e in entries {
        dkrt_abi::mem::wr32(rb.add(at), e.owner);
        dkrt_abi::mem::wr32(rb.add(at + 4), e.name);
        dkrt_abi::mem::wr32(rb.add(at + 8), e.limit);
        dkrt_abi::mem::wr32(rb.add(at + 12), e.used);
        dkrt_abi::mem::wr32(rb.add(at + 16), e.largest);
        // beside the limit kind, on the DSP load: this package's voice terms, so that a host judges a selection by the package that will boot
        let offset = if e.owner == CORE && e.name == POOL_DSP_COST {
            voice_offset as u32 & 0x00ff_ffff
        } else {
            0
        };
        dkrt_abi::mem::wr32(rb.add(at + 20), e.limit_kind << 24 | offset);
        at += POOL_ENTRY_BYTES;
    }
    at
}

/// CAPACITY (v2, capability `POOLS`): every pool, paged by start index. Body: `u16 start` (none: 0). Reply: `u16 total`, `u16 start`, `u16 n`, then `n` entries of
/// `POOL_ENTRY_BYTES`: `u32 owner hash`, `u32 name hash`, `u32 limit`, `u32 used`, `u32 largest` (0 where a largest piece has no meaning), `u8 limit kind`, `i24 voice offset` (on `core.dsp_cost`: `VoiceTerms::offset` of this package, else 0).
/// A host asks again from `start + n` until `start + n` reaches `total`.
pub(crate) unsafe fn cmd_capacity(seq: u32, body: *const u8, blen: usize) -> i32 {
    // a host reads this to look at it: the HEAP row shows a current sample (the report itself never walks)
    crate::package::resident::health::refresh_heap_sample();
    let start = if blen >= 2 {
        u16::from_be_bytes([*body, *body.add(1)]) as usize
    } else {
        0
    };
    let mut entries = [EMPTY_POOL; POOL_PAGE_MAX];
    let core = core_figures_from(start);
    let (total, n) = page(&core, pool_row_at, start, &mut entries);
    let at = encode(
        crate::package::resident::transport::rbody().add(1),
        total,
        start,
        &entries[..n],
        dkrt_fit::VoiceTerms::of_profile(dkrt_abi::profiles::limits(device())).offset(),
    );
    crate::package::resident::transport::reply(CMD_CAPACITY, seq, dkrt_sdk::OK, at)
}

/// An entry to size a buffer with.
const EMPTY_POOL: DkrtPool = DkrtPool {
    owner: 0,
    name: 0,
    limit: 0,
    used: 0,
    largest: 0,
    limit_kind: 0,
    label: [0; 4],
};

#[cfg(test)]
mod tests;
