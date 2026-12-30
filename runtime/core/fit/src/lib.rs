//! The fit rule: does a module, from the needs inferred from its `.dkm` (`dkheader`), fit the pools of the device (docs/plans/extensibility.md sections 4 and 6)?
//!
//! The runtime's CAPACITY pools (`dkrt_capacity`: owner, name, limit, used, largest) say what each pool has; a [`Shape`] says how a pool adds up (a sum, or the largest claim counted
//! for every unit of a scale: the DSP voices) and which pool it draws from (`core.dsp_cost`), as the ledger or the generated catalogue knows it. `dkheader::needs_of` gives what a
//! load takes: memory (`MemoryFit`: the file against the staging buffer, the arena blocks, the DSP range and its alignment, which a count cannot express) and its claims on pools
//! (its `USES`, and the voice and effect rows of its DSP section). [`fits_now`] compares them and names the first short pool; [`take`] takes a module's needs out of the pools, so
//! a set is checked by loading its modules in turn (the sum rule: fragmentation is not modelled, so it is conservative). The rule exists only here: the web app uses it
//! through patchkit.wasm and the device tools through `patchkit fit` (packages/patchkit/src/fit.rs).
//!
//! The runtime's module set is fixed per session, so the menu checks a selection against the limits with the other ticked modules taken out
//! (the next boot loads them into an empty runtime), and a host checks against CAPACITY as the device reports it.
#![no_std]

pub mod ledger;
mod voice;
pub use voice::{VoiceTerms, ADAPTER_KEY, REPLACED_KEY};

use dkrt_sdk::proto::{
    CORE_POOLS, CORE_POOL_ARENA, CORE_POOL_DSP_AREA, CORE_POOL_DSP_COST, CORE_POOL_MODULES,
    CORE_POOL_SELECTION, CORE_POOL_STAGE,
};
use dkrt_sdk::{
    DkrtClaim, DkrtFitOut, DkrtPool, DkrtScan, SCAN_AUTHOR, SCAN_CLAIMS, SCAN_COMPAT, SCAN_MAX,
    SCAN_NEEDS,
};

pub use dkheader::{Listing, Needs, ARENA_HDR};

/// The owner hash of the core pools.
const CORE: u32 = dkheader::name_hash("core");

/// The name hash of the core pool at `CORE_POOLS[i]`.
const fn core(i: usize) -> u32 {
    CORE_POOLS[i].0
}

/// How a pool adds up and what it draws from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    /// 0: the pool is the sum of its claims. Else the largest claim counts for each of `scale` units (the DSP voices): the pool's value is `voice.load(scale, largest)`.
    pub scale: u32,
    /// What a voice costs beside the claim and what it replaces; [`VoiceTerms::NONE`] for a pool that is not the DSP voices'.
    pub voice: VoiceTerms,
    /// The pool whose value this one adds to (`core.dsp_cost`), as owner and name hashes; name 0: none.
    pub parent_owner: u32,
    pub parent_name: u32,
}

/// A pool as the fit holds it: the CAPACITY figures and the shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pool {
    pub row: DkrtPool,
    pub shape: Shape,
}

/// The first short pool: who it is, what the module needs and what is free (bytes, or a count), and the pool's menu label for the texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Short {
    pub owner: u32,
    pub name: u32,
    pub need: u32,
    pub free: u32,
    pub label: [u8; 4],
}

impl Short {
    /// Whether this is the core pool `i` of `CORE_POOLS`.
    pub fn is_core(&self, i: usize) -> bool {
        self.owner == CORE && self.name == core(i)
    }
}

/// The index of the pool (`owner`, `name`) in `pools`. A claim on the rows of a shared platform table names the table: its pool is `core.table.<name>`.
fn find(pools: &[Pool], owner: u32, name: u32) -> Option<usize> {
    let (owner, name) = if owner == dkheader::TABLE_ROWS_OWNER {
        (CORE, name ^ dkheader::TABLE_ROWS_OWNER)
    } else {
        (owner, name)
    };
    pools
        .iter()
        .position(|p| p.row.owner == owner && p.row.name == name)
}

fn core_at(pools: &[Pool], i: usize) -> Option<usize> {
    find(pools, CORE, core(i))
}

fn free(r: &DkrtPool) -> u32 {
    r.limit.saturating_sub(r.used)
}

fn short(p: &Pool, need: u32, room: u32) -> Short {
    Short {
        owner: p.row.owner,
        name: p.row.name,
        need,
        free: room,
        label: p.row.label,
    }
}

/// What a claim of `units` on pool `i` adds to it and to the pools it draws from: (the pool's new value, its new largest claim). A `Sum` pool adds `units` and its largest
/// piece is what is left; a `Max` pool is `largest * scale`.
fn after(pools: &[Pool], i: usize, units: u32) -> (u32, u32) {
    let p = &pools[i];
    if p.shape.scale == 0 {
        (
            p.row.used.saturating_add(units),
            p.row.largest.saturating_sub(units),
        )
    } else {
        let top = if units > p.row.largest {
            units
        } else {
            p.row.largest
        };
        (p.shape.voice.load(p.shape.scale, top), top)
    }
}

/// The pool a pool draws from, when it is in `pools`.
fn parent(pools: &[Pool], i: usize) -> Option<usize> {
    let s = pools[i].shape;
    if s.parent_name == 0 {
        None
    } else {
        find(pools, s.parent_owner, s.parent_name)
    }
}

/// None when a claim of `units` on the pool (`owner`, `name`) fits it and the pools it draws from, else the first short pool. A pool the capacity lacks is not judged.
fn claim_fits(pools: &[Pool], owner: u32, name: u32, units: u32) -> Option<Short> {
    let i = find(pools, owner, name)?;
    let (value, _) = after(pools, i, units);
    let added = value.saturating_sub(pools[i].row.used);
    if value > pools[i].row.limit {
        return Some(short(&pools[i], added, free(&pools[i].row)));
    }
    let mut at = parent(pools, i);
    let mut depth = 0;
    while let Some(j) = at {
        if added > free(&pools[j].row) {
            return Some(short(&pools[j], added, free(&pools[j].row)));
        }
        at = parent(pools, j);
        depth += 1;
        if depth == 4 {
            break;
        }
    }
    None
}

/// Takes `units` into pool `i` and into the pools it draws from.
fn claim_take(pools: &mut [Pool], i: usize, units: u32) {
    let (value, largest) = after(pools, i, units);
    let added = value.saturating_sub(pools[i].row.used);
    pools[i].row.used = value;
    pools[i].row.largest = largest;
    let mut at = parent(pools, i);
    let mut depth = 0;
    while let Some(j) = at {
        pools[j].row.used = pools[j].row.used.saturating_add(added);
        at = parent(pools, j);
        depth += 1;
        if depth == 4 {
            break;
        }
    }
}

/// What a selection takes of the DSP block, in instructions per block, and whether it fits the headroom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DspCheck {
    /// The voices' load ([`VoiceTerms::load`] of the largest machine) plus `sum(fx)`.
    pub own: u32,
    pub headroom: u32,
    pub fits: bool,
}

/// The load of a selection of `voices` voices: the largest per-voice machine cost counts for every voice ([`VoiceTerms::load`]), the effect costs add up (saturating).
pub fn dsp_own(voices: u32, terms: VoiceTerms, voice_max: u32, fx_sum: u32) -> u32 {
    terms.load(voices, voice_max).saturating_add(fx_sum)
}

/// The selection rule: `voices * max(0, max(machines) + adapter - replaced) + sum(fx) <= headroom`, with no voice load when no machine is selected. `machines` are the per-voice costs of the selected machine modules (the worst steady
/// block of one voice), `fx` the costs of the effects. The stock firmware's load and the safety margin are already out of `headroom`.
pub fn check_selection(
    voices: u32,
    headroom: u32,
    terms: VoiceTerms,
    machines: &[u32],
    fx: &[u32],
) -> DspCheck {
    let mut voice_max = 0;
    for &m in machines {
        if m > voice_max {
            voice_max = m;
        }
    }
    let mut fx_sum = 0u32;
    for &f in fx {
        fx_sum = fx_sum.saturating_add(f);
    }
    let own = dsp_own(voices, terms, voice_max, fx_sum);
    DspCheck {
        own,
        headroom,
        fits: own <= headroom,
    }
}

/// None when the module fits `pools`, else the first short pool: the memory first (the loader's own order of refusals: the staging buffer, the module records, the selection, the DSP area,
/// the arena), then its claims in the order its header lists them. An `if` chain, not a `match`: dense arms become a PC-relative jump table, which is not ColdFire code.
pub fn fits_now(n: &Needs, pools: &[Pool]) -> Option<Short> {
    if let Some(i) = core_at(pools, CORE_POOL_STAGE) {
        if n.file_size > pools[i].row.largest {
            return Some(short(&pools[i], n.file_size, pools[i].row.largest));
        }
    }
    for k in [CORE_POOL_MODULES, CORE_POOL_SELECTION] {
        if let Some(i) = core_at(pools, k) {
            if 1 > free(&pools[i].row) {
                return Some(short(&pools[i], 1, free(&pools[i].row)));
            }
        }
    }
    if let Some(i) = core_at(pools, CORE_POOL_DSP_AREA) {
        let room = free(&pools[i].row).min(pools[i].row.largest);
        if n.dsp_need() > room {
            return Some(short(&pools[i], n.dsp_need(), room));
        }
    }
    if let Some(i) = core_at(pools, CORE_POOL_ARENA) {
        let r = &pools[i].row;
        let total = n.arena_total();
        if total > free(r) {
            return Some(short(&pools[i], total, free(r)));
        }
        let room = r.largest + ARENA_HDR;
        if n.arena.max(n.arena_xfer) > room {
            return Some(short(&pools[i], n.arena.max(n.arena_xfer), room));
        }
    }
    for c in n.claims() {
        if let Some(s) = claim_fits(pools, c.owner, c.resource, c.count) {
            return Some(s);
        }
    }
    None
}

/// Make `pools` the pools of a runtime that has loaded nothing as far as the modules of a set go: the core pools unused and their whole limit free, as the next boot sees
/// them (the module set is fixed per session). The arena starts one block header short of its limit and the DSP area 8 bytes short (its first range starts at an offset that is not
/// 8-aligned); the staging buffer is not a pool that a load uses up. The pools the modules claim are emptied by [`empty_claimed`].
pub fn empty(pools: &mut [Pool]) {
    for k in [
        CORE_POOL_MODULES,
        CORE_POOL_SELECTION,
        CORE_POOL_ARENA,
        CORE_POOL_DSP_AREA,
        CORE_POOL_DSP_COST,
    ] {
        let Some(i) = core_at(pools, k) else {
            continue;
        };
        let r = &mut pools[i].row;
        r.used = 0;
        r.largest = if k == CORE_POOL_DSP_COST {
            0
        } else if k == CORE_POOL_ARENA {
            r.limit.saturating_sub(ARENA_HDR)
        } else if k == CORE_POOL_DSP_AREA {
            r.limit.saturating_sub(dkheader::DSP_SLACK)
        } else {
            r.limit
        };
    }
}

/// Empties the pools that `n` claims: they hold the claims of the modules that are loaded now, which the next boot makes again. The value the pool contributed leaves the pools
/// it draws from. Call it for every module of the set before the first [`fits_now`].
pub fn empty_claimed(pools: &mut [Pool], n: &Needs) {
    for c in n.claims() {
        let Some(i) = find(pools, c.owner, c.resource) else {
            continue;
        };
        let gone = pools[i].row.used;
        let mut at = parent(pools, i);
        let mut depth = 0;
        while let Some(j) = at {
            pools[j].row.used = pools[j].row.used.saturating_sub(gone);
            at = parent(pools, j);
            depth += 1;
            if depth == 4 {
                break;
            }
        }
        let p = &mut pools[i];
        p.row.used = 0;
        p.row.largest = if p.shape.scale == 0 { p.row.limit } else { 0 };
    }
}

/// Take the module's needs out of `pools` (what is left once it is loaded). A pool the capacity lacks is ignored.
pub fn take(n: &Needs, pools: &mut [Pool]) {
    let mut use_ = |k: usize, amount: u32| {
        if let Some(i) = core_at(pools, k) {
            let r = &mut pools[i].row;
            r.used = r.used.saturating_add(amount);
            r.largest = r.largest.saturating_sub(amount);
        }
    };
    use_(CORE_POOL_MODULES, 1);
    use_(CORE_POOL_SELECTION, 1);
    use_(CORE_POOL_ARENA, n.arena_total());
    use_(CORE_POOL_DSP_AREA, n.dsp_need());
    for c in n.claims() {
        if let Some(i) = find(pools, c.owner, c.resource) {
            claim_take(pools, i, c.count);
        }
    }
}

/// Load the modules of a set in order: None when all fit, else the index of the first that does not and what it is short of. `pools` is left as
/// the pools after the modules that fit.
pub fn fits_set(set: &[Needs], pools: &mut [Pool]) -> Option<(usize, Short)> {
    for (i, n) in set.iter().enumerate() {
        if let Some(s) = fits_now(n, pools) {
            return Some((i, s));
        }
        take(n, pools);
    }
    None
}

/// The pools the load line shows, in this order, with the label the device shows: the two a user can act on (DSP memory, CPU memory).
/// The module records, the row tables, the staging buffer, the selection paths, the voice rows and the effect slots are not shown.
const LINE: [(usize, &[u8]); 2] = [(CORE_POOL_DSP_AREA, b"DSP"), (CORE_POOL_ARENA, b"CPU")];
/// The longest load line: two labels of three letters, two percents of four characters and a space between.
pub const LINE_MAX: usize = 17;

/// `used` as a percent of `limit`, rounded up: a set that takes anything never reads 0 %, and a resource reads 100 % only when it is full.
/// (u32 arithmetic only: the limits of these resources are at most 2^19, so `used * 100` fits; the module has no 64-bit helpers.)
fn percent(used: u32, limit: u32) -> u32 {
    used.min(limit)
        .saturating_mul(100)
        .saturating_add(limit - 1)
        / limit
}

/// The percents of the DSP memory and the CPU memory of `pools`, in that order ([`load_line`]'s), none for a pool the capacity lacks or that has no limit.
pub fn load_percents(pools: &[Pool]) -> [Option<u32>; 2] {
    let mut out = [None; 2];
    for (at, &(k, _)) in out.iter_mut().zip(LINE.iter()) {
        if let Some(i) = core_at(pools, k) {
            let c = &pools[i].row;
            if c.limit != 0 {
                *at = Some(percent(c.used, c.limit));
            }
        }
    }
    out
}

/// The load line of a selection (the MODULES page, above APPLY & RESTART): `DSP 52% CPU 1%`, always the DSP memory and then the CPU memory of
/// `pools`, which are the pools once the ticked modules are taken out of an empty set (`empty`, `take`). A pool the capacity lacks or that has
/// no limit is left out. Writes into `out` and returns the length (0 when the capacity has neither).
pub fn load_line(pools: &[Pool], out: &mut [u8; LINE_MAX]) -> usize {
    let mut n = 0;
    let mut put = |bytes: &[u8]| {
        for &b in bytes {
            out[n] = b;
            n += 1;
        }
    };
    let mut first = true;
    for (&(_, label), p) in LINE.iter().zip(load_percents(pools)) {
        let Some(p) = p else {
            continue;
        };
        if !first {
            put(b" ");
        }
        first = false;
        put(label);
        put(b" ");
        if p >= 100 {
            put(b"100");
        } else {
            if p >= 10 {
                put(&[b'0' + (p / 10) as u8]);
            }
            put(&[b'0' + (p % 10) as u8]);
        }
        put(b"%");
    }
    n
}

// ---- the verdict of a scanned list (`dkrt_fit`) and its texts ---------------------------------------------------------------

/// The needs a `DkrtScan` entry carries (valid when `SCAN_NEEDS` is set): the memory and the claims.
pub fn scan_needs(e: &DkrtScan) -> Needs {
    let mut n = Needs::default();
    n.file_size = e.need_file_size;
    n.arena = e.need_arena;
    n.arena_xfer = e.need_arena_xfer;
    n.dsp_area = e.need_dsp_area;
    n.dsp_align = e.need_dsp_align;
    let k = (e.claims_n as usize).min(SCAN_CLAIMS);
    for c in &e.claims[..k] {
        // the entry was filled from a `Needs`, so it holds at most as many claims as a `Needs` does
        let _ = n.claim(c.owner, c.name, c.units);
    }
    n
}

/// Put `n` into the `need_*` fields and the claims of `e` and set `SCAN_NEEDS`.
pub fn set_scan_needs(e: &mut DkrtScan, n: &Needs) {
    e.need_file_size = n.file_size;
    e.need_arena = n.arena;
    e.need_arena_xfer = n.arena_xfer;
    e.need_dsp_area = n.dsp_area;
    e.need_dsp_align = n.dsp_align;
    let mut k = 0;
    for c in n.claims() {
        if k < SCAN_CLAIMS {
            e.claims[k] = DkrtClaim {
                owner: c.owner,
                name: c.resource,
                units: c.count,
            };
            k += 1;
        }
    }
    e.claims_n = k as u32;
    e.flags |= SCAN_NEEDS;
}

// The scan entry's author field is the header's (`dkheader::AUTHOR_BYTES`); its `kind` and `category` are the header's own numbers, declared once in `sdk/decl`.
const _: () = assert!(SCAN_AUTHOR == dkheader::AUTHOR_BYTES);

/// Put what the menu lists of a file into `e`: its needs ([`set_scan_needs`]) and its version, type, category and author.
pub fn set_scan_listing(e: &mut DkrtScan, l: &Listing) {
    set_scan_needs(e, &l.needs);
    e.version = l.version;
    e.kind = l.identity.kind();
    e.category = l.identity.category();
    e.author = *l.identity.author_field();
    e.name = *l.name.field();
}

/// A text written into a zero-filled buffer; it keeps the last byte 0 and drops what does not fit.
struct Out<'a> {
    b: &'a mut [u8],
    n: usize,
}

impl Out<'_> {
    fn s(&mut self, t: &[u8]) -> &mut Self {
        for &c in t {
            if self.n + 1 < self.b.len() {
                self.b[self.n] = c;
                self.n += 1;
            }
        }
        self
    }
    fn num(&mut self, mut v: u32) -> &mut Self {
        let mut tmp = [0u8; 10];
        let mut k = 0;
        loop {
            tmp[k] = b'0' + (v % 10) as u8;
            v /= 10;
            k += 1;
            if v == 0 {
                break;
            }
        }
        while k > 0 {
            k -= 1;
            self.s(&tmp[k..k + 1]);
        }
        self
    }
}

/// `n` bytes in K for a row: `<1K`, `259K`, `1.2M`.
pub fn size_k(out: &mut [u8], n: u32) {
    let mut t = Out { b: out, n: 0 };
    if n < 1024 {
        t.s(b"<1K");
    } else if n.div_ceil(1024) < 1000 {
        t.num(n.div_ceil(1024)).s(b"K");
    } else {
        let tenth = (n / 1024 * 10) / 1024;
        t.num(tenth / 10).s(b".").num(tenth % 10).s(b"M");
    }
}

/// The text a short pool is named by: the core pools by what a person calls them, any other by the 4 characters of its label (`POOL` when it has none).
fn short_name(out: &mut Out, s: &Short) {
    let named: [(usize, &[u8]); 6] = [
        (CORE_POOL_MODULES, b"MODULES"),
        (CORE_POOL_SELECTION, b"SELECTED"),
        (CORE_POOL_ARENA, b"CPU"),
        (CORE_POOL_STAGE, b"FILE"),
        (CORE_POOL_DSP_AREA, b"DSP"),
        (CORE_POOL_DSP_COST, b"DSP LOAD"),
    ];
    for (i, t) in named {
        if s.is_core(i) {
            out.s(t);
            return;
        }
    }
    if s.label == [0; 4] {
        out.s(b"POOL");
    } else {
        let mut end = 4;
        while end > 0 && s.label[end - 1] == b' ' {
            end -= 1;
        }
        out.s(&s.label[..end]);
    }
}

/// What is short, in K for bytes and as numbers for rows and slots (the need rounded up, what is free rounded down): `DSP 400K > 254K FREE`, in a
/// popup; `compact` for a list row: `DSP 400K>254K`. `out` is zero-filled first.
pub fn short_text(out: &mut [u8], s: &Short, compact: bool) {
    for b in out.iter_mut() {
        *b = 0;
    }
    let mut t = Out { b: out, n: 0 };
    short_name(&mut t, s);
    t.s(b" ");
    let bytes =
        s.is_core(CORE_POOL_ARENA) || s.is_core(CORE_POOL_DSP_AREA) || s.is_core(CORE_POOL_STAGE);
    let gt: &[u8] = if compact { b">" } else { b" > " };
    if bytes {
        t.num(s.need.div_ceil(1024))
            .s(b"K")
            .s(gt)
            .num(s.free / 1024)
            .s(b"K");
    } else {
        t.num(s.need).s(gt).num(s.free);
    }
    if !compact {
        t.s(if s.is_core(CORE_POOL_STAGE) {
            b" MAX"
        } else {
            b" FREE"
        });
    }
}

/// Which entries fit. A module set is fixed per session, so the ticked set loads at the next boot into an empty runtime: `caps` becomes the limits
/// (nothing used), the ticked entries are taken in list order (one that no longer fits is flagged and not taken), then each unticked entry is
/// checked against what the ticked ones leave. An entry without `SCAN_COMPAT` or `SCAN_NEEDS` has no verdict. At most `SCAN_MAX` entries.
/// Returns the [`load_percents`] of the ticked set, which the load line shows; none when nothing is ticked.
pub fn fit_set(
    pools: &mut [Pool],
    entries: &[DkrtScan],
    ticked: &[u8],
    out: &mut DkrtFitOut,
) -> [Option<u32>; 2] {
    // SAFETY: `DkrtFitOut` is plain integers; all zero is a valid value
    unsafe { core::ptr::write_bytes(out as *mut DkrtFitOut, 0, 1) };
    let n = if entries.len() > SCAN_MAX {
        SCAN_MAX
    } else {
        entries.len()
    };
    out.count = n as u32;
    empty(pools);
    for e in entries.iter().take(n) {
        // a file that does not load claims nothing, so it resets nothing
        if e.flags & SCAN_NEEDS != 0 && e.flags & SCAN_COMPAT != 0 {
            empty_claimed(pools, &scan_needs(e));
        }
    }
    let tick = |i: usize| i < ticked.len() && ticked[i] != 0;
    for i in 0..n {
        if entries[i].flags & SCAN_NEEDS != 0 {
            let nd = scan_needs(&entries[i]);
            size_k(&mut out.rows[i].mem, nd.arena + nd.dsp_area);
        }
    }
    let mut load = [None; 2];
    for pass in 0..2 {
        if pass == 1 {
            // the ticked modules that fit are taken: the DSP and CPU memory of the limits they leave
            let mut any = false;
            for i in 0..n {
                any |= tick(i);
            }
            if any {
                let mut buf = [0u8; LINE_MAX];
                let len = load_line(pools, &mut buf);
                out.line[..len].copy_from_slice(&buf[..len]);
                load = load_percents(pools);
            }
        }
        for i in 0..n {
            let e = &entries[i];
            if e.flags & SCAN_NEEDS == 0 || e.flags & SCAN_COMPAT == 0 || tick(i) != (pass == 0) {
                continue;
            }
            let nd = scan_needs(e);
            match fits_now(&nd, pools) {
                None => {
                    if pass == 0 {
                        take(&nd, pools);
                    }
                }
                Some(s) => {
                    let r = &mut out.rows[i];
                    r.wont = 1;
                    r.short_owner = s.owner;
                    r.short_name = s.name;
                    r.short_need = s.need;
                    r.short_free = s.free;
                    short_text(&mut r.reason, &s, false);
                    short_text(&mut r.brief, &s, true);
                }
            }
        }
    }
    load
}

mod refusal;
mod scan_file;
#[cfg(test)]
mod scan_tests;
pub use refusal::Refusal;
pub use scan_file::set_scan_file;
#[cfg(test)]
mod tests;
