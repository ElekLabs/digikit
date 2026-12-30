//! The hook installer (docs/plans/runtime-and-services.md, R12-3): writes a `jmp.l` to the entry of a service over each hook site and writes the stock bytes
//! back on restore. The sites come from the port file (`SITES`): address, displaced length and the check value of the stock bytes. Generic over `Platform`,
//! so the host tests run it on `FakePlatform`, whose call log is the fake of the installer.
//!
//! A package takes three kinds of entry here: hook sites (a `jmp.l` over the stock code), patches (plain bytes of 1, 2 or 4 at a data site: a table pointer or a bound, with the value
//! the service gave in `init`) and slot words. All-or-nothing per provider, the hooks and the patches together: the layout is checked and the live stock bytes are read (kept for the
//! restore) and compared with the port file's check value outside the interrupt mask, so the mask is held only for the compare of the live bytes with that copy (a site that changed
//! meanwhile refuses, nothing written), the writes, the flush of the covered lines and the slot words. A refusal writes nothing. The restore writes the saved bytes back, the patches in
//! the reverse of the order they went in, then the hooks.

use super::cf_code::{word, JMP_L, NOP};
use super::relay::RelayPool;
use super::tail_build::TailBuild;
use crate::package::provider_rows::{sort_key, SortKey};
use core::num::NonZeroU32;
use dkheader::{RelayPolicy, CTX_TASK};
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_sdk::*;
use step::{Plan, Step};

mod backend;
mod dsp_installer;
mod step;

pub use backend::Backend;
pub use dsp_installer::{DspInstaller, DspItems, DSP_SLOT_WORDS};

/// One hook site a service takes, from the port file's `SITES` item of the hook and the service's `HOOKS` item: where the site is, how many stock bytes it
/// displaces, the check value of those bytes (the first 8 bytes of their SHA-256), the image offset of the service's entry that the site jumps to and the context of the
/// firmware code at the site (`dkheader::CTX_*`, from the flags of the `SITES` item; `CTX_TASK` when the port file names none).
#[derive(Clone, Copy)]
pub struct HookItem {
    pub addr: u32,
    pub len: u32,
    pub check: [u8; 8],
    pub entry: u32,
    pub ctx: u8,
    /// How the site is hooked.
    pub mode: HookMode,
}

/// How a hook site is patched.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HookMode {
    /// A `jmp.l` over the stock bytes to the service's entry, written at the start and restored at the stop.
    Plain,
    /// The site goes through the relay pool (the port file's `FLAG_RELAY`, `relay/pool.rs`): it is patched once to the thunk of its pool entry, and `entry` becomes the callback of a row in the
    /// entry's list. `tail` builds the site's tail from the port file's recipe (offsets and addresses patchkit decided) and the live stock bytes, into the pool entry, which the stub continues
    /// through; `policy` is the site's, from the port file's flag bits. Any context: the writes follow the rules of the site's context (`install_gated`).
    Relay {
        tail: TailBuild,
        policy: RelayPolicy,
    },
}

/// One patch a service takes, from the port file's `SITES` item of the patch and the value the service declared in `init`: where the bytes are, how many (1, 2 or 4), the check value
/// of the stock bytes and the value that replaces them (big-endian, the low `len` bytes).
#[derive(Clone, Copy)]
pub struct PatchItem {
    pub addr: u32,
    pub len: u32,
    pub check: [u8; 8],
    pub value: u32,
    /// As [`HookItem::ctx`]: the context of the code that reads the bytes.
    pub ctx: u8,
}

/// The ColdFire items of one record: its hook sites (`hooks`, with the entries in the image at `image_base`), its patches and the slot words it fills (address, value), and the
/// [`Gate`] of the install.
pub struct CfItems<'a> {
    pub hooks: &'a [HookItem],
    pub patches: &'a [PatchItem],
    pub image_base: u32,
    pub image_size: u32,
    pub slots: &'a [(u32, u32)],
    pub gate: Gate<'a>,
    /// Where the record's relay rows stand in the callback order (`ProvRec::sort_key`): the rows of a relay site are kept in this order.
    pub key: SortKey,
}

/// A task of a priority below the UI task's that can be inside a `task` hook (the BgWorker, the console task) and the place of the word that says whether it waits: the task is
/// parked iff the waiter word of its top-level wait object holds its own TCB (the kernel's pend stores the TCB there before it blocks and the post clears it, so a task that is
/// running or was just woken reads "not parked"). The waiter word is at `*wait + off` when `indirect` (the wait object hangs off a cell: the BgWorker singleton), else at
/// `wait + off`; a cell that holds 0 is a task without its object yet, which reads "not parked". `made` (0: none) is the offset from `wait` of a word that is 0 until the task's
/// wait object is built: a task whose object was never built does not exist (the firmware creates the console task only on a unit with its serial-console flag), so it cannot be
/// inside a hook and reads "parked".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Park {
    pub tcb: u32,
    pub wait: u32,
    pub indirect: bool,
    pub off: u32,
    pub made: u32,
}

/// Most tasks the installer waits for.
pub const PARKS_MAX: usize = 4;

/// When the installer may write: a hook site or patch of context `CTX_TASK` is written or restored at run time (`live`) only while every task of `parks` is parked, checked
/// under the interrupt mask, which keeps the UI task (the task that writes) from being preempted between the check and the writes. Otherwise `E_BUSY` and nothing changed; the
/// caller asks again on a later pass. `ui` and `irq` sites never wait, and nothing waits at the boot, when the tasks have not run yet. `parks` is `None` when the port file
/// does not list the facts: a `task` site then answers `E_IMPORT`.
#[derive(Clone, Copy)]
pub struct Gate<'a> {
    pub live: bool,
    pub parks: Option<&'a [Park]>,
    /// The operation whose events a wait adds (`Loader::logging_op`): `None` while the operation is quiet (a retry that logs nothing), 0 for no numbered operation.
    pub op: Option<u32>,
}

/// Why a gate does not let a write through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A task is not parked: `task` is the first one found so, its place in the port file's list (read under the same mask as the answer). Nothing changed; ask again on a later pass.
    Busy { task: usize },
    /// The port file lists no task facts, so a `task` site cannot be gated.
    NoTaskFacts,
}

impl Refusal {
    /// The status an install answers with.
    pub fn status(self) -> i32 {
        if let Refusal::Busy { .. } = self {
            E_BUSY
        } else {
            E_IMPORT
        }
    }
}

impl Gate<'static> {
    /// The boot (and a test that has no task): no waiting.
    pub const BOOT: Gate<'static> = Gate {
        live: false,
        parks: Some(&[]),
        op: Some(0),
    };
}

impl<'a> Gate<'a> {
    /// The gate whose wait events belong to operation `op`.
    pub fn in_op(mut self, op: Option<u32>) -> Gate<'a> {
        self.op = op;
        self
    }
}

impl Gate<'_> {
    /// `Ok` when every task is parked (or the gate is not live); else the first task that is not. PlatformCall it under the mask. The gate evaluates the tasks once.
    unsafe fn clear<P: PackagePlatform>(&self, p: &P) -> Result<(), Refusal> {
        if !self.live {
            return Ok(());
        }
        let Some(parks) = self.parks else {
            return Err(Refusal::NoTaskFacts);
        };
        let Some(i) = parks.iter().position(|k| !parked(p, k)) else {
            return Ok(());
        };
        // the task that is not parked is the event's detail; a quiet operation has no number to log under (its owner notes a change)
        if let (Some(op), true) = (self.op, crate::package::lifecycle::trace_on()) {
            crate::package::lifecycle::trace_emit(
                op,
                dkrt_lifecycle::Phase::Note,
                dkrt_lifecycle::Step::ParkWait,
                crate::package::lifecycle::TRACE_NO_PACKAGE,
                0,
                E_BUSY,
                i as u32,
            );
        }
        Err(Refusal::Busy { task: i })
    }
}

/// Copy the part of `stock` (the bytes at `at`) that lies inside `[addr, end)` into `cur` (the bytes at `addr`).
fn overlay(cur: &mut [u8], addr: u32, end: u32, at: u32, stock: &[u8]) {
    let stock_end = at.wrapping_add(stock.len() as u32);
    let from = addr.max(at);
    let to = end.min(stock_end);
    let mut a = from;
    while a < to {
        cur[(a - addr) as usize] = stock[(a - at) as usize];
        a += 1;
    }
}

/// Whether the task of `k` waits at its top-level wait object now.
unsafe fn parked<P: PackagePlatform>(p: &P, k: &Park) -> bool {
    let mut at = k.wait;
    if k.indirect {
        at = word(p, at);
        // a zero cell: the singleton is built on first use and does not exist yet, so no task is inside a hook (under the mask nothing builds it)
        if at == 0 {
            return true;
        }
    }
    if k.made != 0 && word(p, at.wrapping_add(k.made)) == 0 {
        return true;
    }
    word(p, at.wrapping_add(k.off)) == k.tcb
}

/// Installed sites at most (`[limits.format] install_sites` of sdk/sdk.toml): 48 today, over all providers.
pub const SITES_MAX: usize = dkheader::INSTALL_SITES as usize;
/// Installed patches at most (`install_patches`), over all providers: the patch log.
pub const PATCHES_MAX: usize = dkheader::INSTALL_PATCHES as usize;
/// Patches of one service file (`service_patches_max`).
pub const SERVICE_PATCHES_MAX: usize = dkheader::SERVICE_PATCHES_MAX as usize;

/// One installed plain hook site, owned by record `rec`, with the stock bytes its restore writes back. A relay site is not here: the relay pool holds it (`relay/pool.rs`).
#[derive(Clone, Copy)]
pub struct Site {
    pub rec: u8,
    pub addr: u32,
    pub len: u8,
    /// The context of the code at the site (`dkheader::CTX_*`): the restore waits for the tasks to be parked for a `CTX_TASK` site.
    pub ctx: u8,
    pub stock: [u8; 64],
}

const EMPTY_SITE: Site = Site {
    rec: 0,
    addr: 0,
    len: 0,
    ctx: 0,
    stock: [0; 64],
};

/// One installed patch, owned by record `rec`: the log entry that gives the stock bytes back.
#[derive(Clone, Copy)]
pub struct PatchSite {
    pub rec: u8,
    pub addr: u32,
    pub len: u8,
    pub ctx: u8,
    pub stock: [u8; 4],
}

const EMPTY_PATCH: PatchSite = PatchSite {
    rec: 0,
    addr: 0,
    len: 0,
    ctx: 0,
    stock: [0; 4],
};

/// The slot words the ColdFire backend filled for each record, kept so that `restore` needs only the record.
const SLOT_WORDS_MAX: usize = dkheader::SLOTS_MAX as usize * dkrt_sdk::PROVIDER_MAX;

pub struct Installer {
    sites: [Site; SITES_MAX],
    n: usize,
    /// The patch log, in the order the patches went in.
    patches: [PatchSite; PATCHES_MAX],
    np: usize,
    slot_words: [(u8, u32); SLOT_WORDS_MAX],
    ns: usize,
    /// The relay pool and its stub (`locate`), given once at attach; [`RelayPool::EMPTY`] (not located) until then or when the image has none, which refuses a relay hook with `E_MISSING`.
    pool: RelayPool,
    /// True in safe mode: `install` does nothing. (Stored inverted: the zero fill of the static keeps the whole loader out of `.data`.)
    disarmed: bool,
}

impl Installer {
    pub const fn new() -> Installer {
        Installer {
            sites: [EMPTY_SITE; SITES_MAX],
            n: 0,
            patches: [EMPTY_PATCH; PATCHES_MAX],
            np: 0,
            slot_words: [(0, 0); SLOT_WORDS_MAX],
            ns: 0,
            pool: RelayPool::EMPTY,
            disarmed: false,
        }
    }

    pub fn set_armed(&mut self, armed: bool) {
        self.disarmed = !armed;
    }

    /// The relay pool and stub that a relay hook's check and install use. Once, at attach: the pool is claimed once at boot, and a second pool would drop the claims of the first, so
    /// a call on an installer that has its pool is a no-op (the existing pool, with its claims, stays).
    pub(crate) fn locate(&mut self, pool: RelayPool) {
        if !self.pool.is_located() {
            self.pool = pool;
        }
    }

    /// Installed plain sites of all records.
    pub fn count(&self) -> usize {
        self.n
    }

    /// Installed patches of all records.
    pub fn patch_count(&self) -> usize {
        self.np
    }

    /// The step of each hook of `hooks`, nothing written: a plain hook is patched, a relay hook claims a pool entry or joins the entry of its own site (a `Single` site only when nobody else, but
    /// `leaving`, the record a reload is about to stop, owns it). The pool is known from attach: a check refuses what the install would, before anything is stopped. `E_MISSING` when a relay hook
    /// finds no pool, `E_PLAN_OWNER` when its site overlaps another claim or is a `Single` site with another owner, `E_PLAN_FIT` when the free entries or row cells are too few.
    unsafe fn plan<P: PackagePlatform>(
        &self,
        p: &P,
        hooks: &[HookItem],
        leaving: Option<u8>,
    ) -> Result<Plan, i32> {
        if hooks.len() > SITES_MAX {
            return Err(E_PLAN_FIT);
        }
        let mut plan = Plan::new(hooks.len());
        let mut relays = hooks
            .iter()
            .filter(|h| matches!(h.mode, HookMode::Relay { .. }))
            .map(|h| (h.addr, h.len))
            .peekable();
        if relays.peek().is_none() {
            return Ok(plan);
        }
        if !self.pool.is_located() {
            return Err(E_MISSING);
        }
        let pool = &self.pool;
        pool.can_take(p, relays, leaving)?;
        for (i, h) in hooks.iter().enumerate() {
            if let HookMode::Relay { tail, policy } = h.mode {
                plan.set(
                    i,
                    match pool.join(p, h.addr, h.len, leaving) {
                        Some(id) => Step::Join(id),
                        None => Step::Claim { tail, policy },
                    },
                );
            }
        }
        Ok(plan)
    }

    /// Whether `len` bytes at `addr` overlap the site of a relay claim.
    fn claimed(&self, addr: u32, len: u32) -> bool {
        self.pool.overlaps(addr, len)
    }

    /// The layout of the items, nothing written: capacity, lengths and entries, and that no site overlaps an installed one or another item of the batch; the plan of the hooks. Errors: `E_RANGE` (length,
    /// a patch value wider than its length, entry), `E_MISSING` (a relay hook and no pool), `E_PLAN_FIT` (no room in the site table, the patch log, the pool or the row pool), `E_PLAN_OWNER` (an
    /// installed site, patch or relay entry, a `Single` relay site with another owner, or an earlier item, overlaps).
    #[inline(never)]
    unsafe fn layout<P: PackagePlatform>(
        &self,
        p: &P,
        hooks: &[HookItem],
        patches: &[PatchItem],
        image_size: u32,
        except: Option<u8>,
    ) -> Result<Plan, i32> {
        let plan = self.plan(p, hooks, except)?;
        let (own_sites, own_patches) = self.held_by(except);
        if self.n - own_sites + plan.plain() > SITES_MAX
            || self.np - own_patches + patches.len() > PATCHES_MAX
        {
            return Err(E_PLAN_FIT);
        }
        let mut i = 0;
        while i < hooks.len() {
            let b = &hooks[i];
            let len = b.len as usize;
            if !(6..=64).contains(&len) || len % 2 != 0 || b.entry >= image_size {
                return Err(E_RANGE);
            }
            // a relay hook's claim was checked against the pool by the plan; the others must not overlap one
            if (plan.steps()[i] == Step::Patch && self.claimed(b.addr, b.len))
                || self.taken(b.addr, b.len, except)
            {
                return Err(E_PLAN_OWNER);
            }
            let end = b.addr.wrapping_add(b.len);
            let mut j = 0;
            while j < i {
                let o = &hooks[j];
                if b.addr < o.addr + o.len && o.addr < end {
                    return Err(E_PLAN_OWNER);
                }
                j += 1;
            }
            i += 1;
        }
        let mut i = 0;
        while i < patches.len() {
            let b = &patches[i];
            if b.len != 1 && b.len != 2 && b.len != 4 {
                return Err(E_RANGE);
            }
            // the value has to fit the declared length: a longer one would be cut to its low bytes
            if b.len < 4 && b.value >> (8 * b.len) != 0 {
                return Err(E_RANGE);
            }
            if self.claimed(b.addr, b.len) || self.taken(b.addr, b.len, except) {
                return Err(E_PLAN_OWNER);
            }
            let end = b.addr.wrapping_add(b.len);
            let mut j = 0;
            while j < hooks.len() {
                if b.addr < hooks[j].addr + hooks[j].len && hooks[j].addr < end {
                    return Err(E_PLAN_OWNER);
                }
                j += 1;
            }
            let mut j = 0;
            while j < i {
                let o = &patches[j];
                if b.addr < o.addr + o.len && o.addr < end {
                    return Err(E_PLAN_OWNER);
                }
                j += 1;
            }
            i += 1;
        }
        Ok(plan)
    }

    /// Whether `len` bytes at `addr` overlap an installed plain hook site or patch. The sites and patches of `except`, the record a replace stops, are freed.
    fn taken(&self, addr: u32, len: u32, except: Option<u8>) -> bool {
        let end = addr.wrapping_add(len);
        let mut j = 0;
        while j < self.n {
            let s = &self.sites[j];
            let freed = Some(s.rec) == except;
            if !freed && addr < s.addr + s.len as u32 && s.addr < end {
                return true;
            }
            j += 1;
        }
        let mut j = 0;
        while j < self.np {
            let s = &self.patches[j];
            if Some(s.rec) != except && addr < s.addr + s.len as u32 && s.addr < end {
                return true;
            }
            j += 1;
        }
        false
    }

    /// Pass 1: check every item, write nothing: the layout, then the check value of the live bytes of each site (`E_HOOK_STOCK`: the live bytes are not the stock bytes). The service
    /// file's own check (`service_check`) runs it before `init`, so a firmware that is not stock refuses the file before anything is allocated.
    #[inline(never)]
    pub unsafe fn check<P: PackagePlatform>(
        &self,
        p: &P,
        hooks: &[HookItem],
        patches: &[PatchItem],
        image_size: u32,
    ) -> Result<(), i32> {
        let plan = self.layout(p, hooks, patches, image_size, None)?;
        let mut i = 0;
        while i < hooks.len() {
            if plan.steps()[i].needs_stock_check()
                && super::port::site_check(p, hooks[i].addr, hooks[i].len as usize)
                    != hooks[i].check
            {
                return Err(E_HOOK_STOCK);
            }
            i += 1;
        }
        let mut i = 0;
        while i < patches.len() {
            if super::port::site_check(p, patches[i].addr, patches[i].len as usize)
                != patches[i].check
            {
                return Err(E_HOOK_STOCK);
            }
            i += 1;
        }
        Ok(())
    }

    /// The sites and patches installed for record `except` that its stop frees (zero when none).
    fn held_by(&self, except: Option<u8>) -> (usize, usize) {
        let Some(r) = except else { return (0, 0) };
        (
            self.sites[..self.n].iter().filter(|s| s.rec == r).count(),
            self.patches[..self.np]
                .iter()
                .filter(|s| s.rec == r)
                .count(),
        )
    }

    /// [`Installer::check`] for a file that is to replace record `rec`, which is installed now: the sites and patches of `rec` do not count as taken, and where the live bytes lie
    /// inside a site of `rec` the saved stock bytes stand in for them (the live ones are the `jmp.l` to the old code). The reload's check, before anything is taken down.
    #[inline(never)]
    pub unsafe fn check_replacing<P: PackagePlatform>(
        &self,
        p: &P,
        rec: u8,
        hooks: &[HookItem],
        patches: &[PatchItem],
        image_size: u32,
    ) -> Result<(), i32> {
        let plan = self.layout(p, hooks, patches, image_size, Some(rec))?;
        let mut i = 0;
        while i < hooks.len() {
            if plan.steps()[i].needs_stock_check()
                && self.stock_check(p, rec, hooks[i].addr, hooks[i].len as usize) != hooks[i].check
            {
                return Err(E_HOOK_STOCK);
            }
            i += 1;
        }
        let mut i = 0;
        while i < patches.len() {
            if self.stock_check(p, rec, patches[i].addr, patches[i].len as usize)
                != patches[i].check
            {
                return Err(E_HOOK_STOCK);
            }
            i += 1;
        }
        Ok(())
    }

    /// The check value of `len` bytes at `addr` as they were before record `rec` installed anything: the live bytes, with the saved stock bytes of `rec`'s sites and patches over them.
    unsafe fn stock_check<P: PackagePlatform>(
        &self,
        p: &P,
        rec: u8,
        addr: u32,
        len: usize,
    ) -> [u8; 8] {
        let mut cur = [0u8; super::port::SITE_LEN_MAX as usize];
        p.read_code(addr, &mut cur[..len]);
        let end = addr.wrapping_add(len as u32);
        let mut j = 0;
        while j < self.n {
            let s = &self.sites[j];
            if s.rec == rec {
                overlay(
                    &mut cur[..len],
                    addr,
                    end,
                    s.addr,
                    &s.stock[..s.len as usize],
                );
            }
            j += 1;
        }
        let mut j = 0;
        while j < self.np {
            let s = &self.patches[j];
            if s.rec == rec {
                overlay(
                    &mut cur[..len],
                    addr,
                    end,
                    s.addr,
                    &s.stock[..s.len as usize],
                );
            }
            j += 1;
        }
        super::port::bytes_check(&cur[..len])
    }

    /// Install the hooks and patches of record `rec` and fill `slots` (slot address, value). Safe mode (not armed): `Ok` with no platform call. The layout is checked, the live bytes
    /// of every site are read into the saved copies and their check value is compared, all outside the mask (SHA-256 of at most 64 bytes a site: two blocks); a refusal writes nothing and
    /// never masks. Then one mask: the live bytes are compared with the saved copies (a site changed since the read refuses, nothing written), the writes, the flush of the covered lines, the
    /// slot words, the restore of the mask.
    pub unsafe fn install<P: PackagePlatform>(
        &mut self,
        p: &P,
        rec: u8,
        hooks: &[HookItem],
        patches: &[PatchItem],
        image_base: u32,
        image_size: u32,
        slots: &[(u32, u32)],
    ) -> Result<(), i32> {
        self.install_gated(
            p,
            rec,
            hooks,
            patches,
            image_base,
            image_size,
            slots,
            &Gate::BOOT,
            sort_key(None, 0),
        )
    }

    /// [`Installer::install`] with a [`Gate`]: at run time a `task` site is written only while the tasks of the gate are parked (checked under the mask, with the compare of the
    /// live bytes), else `E_BUSY` (`E_IMPORT` when the port file lists no task facts) with nothing written. The loader's install paths all give the gate of their phase.
    pub unsafe fn install_gated<P: PackagePlatform>(
        &mut self,
        p: &P,
        rec: u8,
        hooks: &[HookItem],
        patches: &[PatchItem],
        image_base: u32,
        image_size: u32,
        slots: &[(u32, u32)],
        gate: &Gate<'_>,
        key: SortKey,
    ) -> Result<(), i32> {
        if self.disarmed {
            return Ok(());
        }
        let plan = self.layout(p, hooks, patches, image_size, None)?;
        // the saved copies of the plain sites go to the free end of the tables; they count only once the writes are made. The check value is of the copy, not of a second read of the live
        // bytes. A relay hook to claim has its stock bytes checked here too (its entry is claimed under the mask, after the last refusal); a takeover has no stock bytes to check.
        let (first, firstp) = (self.n, self.np);
        let mut staged = 0;
        let mut i = 0;
        while i < hooks.len() {
            let b = &hooks[i];
            let step = plan.steps()[i];
            i += 1;
            if !step.needs_stock_check() {
                continue;
            }
            let len = b.len as usize;
            let mut stock = [0u8; 64];
            p.read_code(b.addr, &mut stock[..len]);
            if super::port::bytes_check(&stock[..len]) != b.check {
                return Err(E_HOOK_STOCK);
            }
            if step == Step::Patch {
                self.sites[first + staged] = Site {
                    rec,
                    addr: b.addr,
                    len: b.len as u8,
                    ctx: b.ctx,
                    stock,
                };
                staged += 1;
            }
        }
        let mut i = 0;
        while i < patches.len() {
            let b = &patches[i];
            let len = b.len as usize;
            let mut stock = [0u8; 4];
            p.read_code(b.addr, &mut stock[..len]);
            if super::port::bytes_check(&stock[..len]) != b.check {
                return Err(E_HOOK_STOCK);
            }
            self.patches[firstp + i] = PatchSite {
                rec,
                addr: b.addr,
                len: b.len as u8,
                ctx: b.ctx,
                stock,
            };
            i += 1;
        }
        let sr = p.irq_mask();
        // a site that a task below the UI task can be inside is written only while those tasks wait: the UI task holds the mask, so no task runs between this check and the writes
        if hooks.iter().any(|h| h.ctx == CTX_TASK) || patches.iter().any(|h| h.ctx == CTX_TASK) {
            if let Err(e) = gate.clear(p) {
                p.irq_restore(sr);
                return Err(e.status());
            }
        }
        // the compare under the mask: nothing may have changed the sites since the copies were read
        let mut i = 0;
        while i < staged {
            let s = &self.sites[first + i];
            let mut now = [0u8; 64];
            p.read_code(s.addr, &mut now[..s.len as usize]);
            if now[..s.len as usize] != s.stock[..s.len as usize] {
                p.irq_restore(sr);
                return Err(E_HOOK_STOCK);
            }
            i += 1;
        }
        // a relay site to claim has no saved copy (its tail is relocated, not the stock bytes): the live bytes are compared with the check value of the port file
        for (step, b) in plan.steps().iter().zip(hooks) {
            if let Step::Claim { .. } = *step {
                if super::port::site_check(p, b.addr, b.len as usize) != b.check {
                    p.irq_restore(sr);
                    return Err(E_HOOK_STOCK);
                }
            }
        }
        let mut i = 0;
        while i < patches.len() {
            let s = &self.patches[firstp + i];
            let mut now = [0u8; 4];
            p.read_code(s.addr, &mut now[..s.len as usize]);
            if now[..s.len as usize] != s.stock[..s.len as usize] {
                p.irq_restore(sr);
                return Err(E_HOOK_STOCK);
            }
            i += 1;
        }
        // the plan, step by step. A claimed site jumps to the thunk of its pool entry for good; the service's entry is the row, set when the owner takes the entry (a relay hook goes live there).
        // Nothing here refuses: the earlier hooks are patched by the time a later one runs.
        let mut pool = if plan.needs_pool() {
            Some(&mut self.pool)
        } else {
            None
        };
        let mut i = 0;
        while i < hooks.len() {
            let b = &hooks[i];
            let entry = image_base.wrapping_add(b.entry);
            match plan.steps()[i] {
                Step::Patch => {
                    write_jump(p, b.addr, b.len, entry);
                    self.n += 1;
                }
                Step::Claim { tail, policy } => {
                    let pool = pool
                        .as_deref_mut()
                        .expect("a claim has the pool the plan took");
                    let id = pool
                        .claim(p, b.addr, b.len, b.ctx, policy, tail)
                        .expect("the layout checked the length and the plan the free entries");
                    write_jump(p, b.addr, b.len, pool.thunk(id));
                    pool.occupy(p, id, rec, key, entry)
                        .expect("the entry was claimed just above and the plan took the row");
                }
                Step::Join(id) => {
                    let pool = pool
                        .as_deref_mut()
                        .expect("a join has the pool the plan took");
                    pool.occupy(p, id, rec, key, entry)
                        .expect("a join is of a claimed entry and the plan took the row");
                }
            }
            i += 1;
        }
        let mut i = 0;
        while i < patches.len() {
            let b = &patches[i];
            let len = b.len as usize;
            p.write_code(b.addr, &b.value.to_be_bytes()[4 - len..]);
            self.np += 1;
            i += 1;
        }
        // every site this install wrote: a takeover wrote none
        let mut i = 0;
        while i < hooks.len() {
            if plan.steps()[i].patches_site() {
                flush_site(p, hooks[i].addr, hooks[i].len as u8);
            }
            i += 1;
        }
        let mut i = firstp;
        while i < self.np {
            flush_site(p, self.patches[i].addr, self.patches[i].len);
            i += 1;
        }
        let mut i = 0;
        while i < slots.len() {
            p.write_word(slots[i].0, slots[i].1);
            p.flush(slots[i].0 & !15, 16);
            if self.ns < SLOT_WORDS_MAX {
                self.slot_words[self.ns] = (rec, slots[i].0);
                self.ns += 1;
            }
            i += 1;
        }
        p.irq_restore(sr);
        Ok(())
    }

    /// Write the stock bytes back for every patch and hook site of `rec`, clear the slot words it filled and drop the sites. One mask. The patches go back in the reverse of the
    /// order they went in (the log is a stack), then the hooks.
    pub unsafe fn restore<P: PackagePlatform>(&mut self, p: &P, rec: u8) {
        // the boot gate never refuses
        let _ = self.restore_gated(p, rec, &Gate::BOOT);
    }

    /// [`Installer::restore`] with a [`Gate`]: at run time a record with a `task` site is restored only while the tasks of the gate are parked (checked under the mask), else
    /// `E_BUSY` and nothing changed (the caller asks again on a later pass); a record with `ui` and `irq` sites only never waits.
    pub unsafe fn restore_gated<P: PackagePlatform>(
        &mut self,
        p: &P,
        rec: u8,
        gate: &Gate<'_>,
    ) -> Result<(), Refusal> {
        // a record that installed nothing (a file that failed before its install) costs no platform call
        if !self.sites[..self.n].iter().any(|s| s.rec == rec)
            && !self.patches[..self.np].iter().any(|s| s.rec == rec)
            && !self.slot_words[..self.ns].iter().any(|s| s.0 == rec)
            && !self.pool.owned_by(p, rec, None)
        {
            return Ok(());
        }
        let sr = p.irq_mask();
        if self.sites[..self.n]
            .iter()
            .any(|s| s.rec == rec && s.ctx == CTX_TASK)
            || self.patches[..self.np]
                .iter()
                .any(|s| s.rec == rec && s.ctx == CTX_TASK)
            || self.pool.owned_by(p, rec, Some(CTX_TASK))
        {
            if let Err(e) = gate.clear(p) {
                p.irq_restore(sr);
                return Err(e);
            }
        }
        let mut i = self.np;
        while i > 0 {
            i -= 1;
            if self.patches[i].rec == rec {
                let s = self.patches[i];
                p.write_code(s.addr, &s.stock[..s.len as usize]);
                flush_site(p, s.addr, s.len);
                // the log keeps its order: the entries behind this one move up
                let mut k = i;
                while k + 1 < self.np {
                    self.patches[k] = self.patches[k + 1];
                    k += 1;
                }
                self.np -= 1;
                self.patches[self.np] = EMPTY_PATCH;
            }
        }
        let mut i = 0;
        while i < self.n {
            if self.sites[i].rec == rec {
                let s = self.sites[i];
                p.write_code(s.addr, &s.stock[..s.len as usize]);
                flush_site(p, s.addr, s.len);
                self.n -= 1;
                self.sites[i] = self.sites[self.n];
                self.sites[self.n] = EMPTY_SITE;
            } else {
                i += 1;
            }
        }
        // a relay site keeps its patch for the session: the rows of the record leave their lists (the stub continues through the tail when a list is empty) and the entries stay for a later owner
        self.pool.vacate(p, rec);
        let mut i = 0;
        while i < self.ns {
            if self.slot_words[i].0 == rec {
                let at = self.slot_words[i].1;
                p.write_word(at, 0);
                p.flush(at & !15, 16);
                self.ns -= 1;
                self.slot_words[i] = self.slot_words[self.ns];
                self.slot_words[self.ns] = (0, 0);
            } else {
                i += 1;
            }
        }
        p.irq_restore(sr);
        Ok(())
    }
}

impl Backend for Installer {
    type Items<'a> = CfItems<'a>;
    unsafe fn install<P: PackagePlatform>(
        &mut self,
        p: &P,
        rec: u8,
        items: &CfItems<'_>,
    ) -> Result<(), i32> {
        Installer::install_gated(
            self,
            p,
            rec,
            items.hooks,
            items.patches,
            items.image_base,
            items.image_size,
            items.slots,
            &items.gate,
            items.key,
        )
    }
    /// The boot gate: the loader restores through [`Installer::restore_gated`], which has the gate of its phase.
    unsafe fn restore<P: PackagePlatform>(&mut self, p: &P, rec: u8) {
        Installer::restore(self, p, rec)
    }
    fn count(&self) -> usize {
        self.n
    }
}

/// Write `jmp.l target` at `addr` over `len` bytes (the rest `nop`). The caller holds the mask and flushes.
unsafe fn write_jump<P: PackagePlatform>(p: &P, addr: u32, len: u32, target: u32) {
    let mut bytes = [0u8; 64];
    let mut k = 0;
    while k < 64 {
        bytes[k..k + 2].copy_from_slice(&NOP.to_be_bytes());
        k += 2;
    }
    bytes[0..2].copy_from_slice(&JMP_L.to_be_bytes());
    bytes[2..6].copy_from_slice(&target.to_be_bytes());
    p.write_code(addr, &bytes[..len as usize]);
}

/// Flush the 16-byte lines that cover `len` bytes at `addr`.
fn flush_site<P: PackagePlatform>(p: &P, addr: u32, len: u8) {
    let start = addr & !15;
    let end = (addr + len as u32 + 15) & !15;
    p.flush(start, end - start);
}

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod relay_tests;

#[cfg(test)]
mod tests;
