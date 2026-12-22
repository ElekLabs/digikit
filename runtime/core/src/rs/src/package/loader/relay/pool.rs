//! The relay pool (docs/plans/site-relay.md sections 3.3, 3.4 and 3.12): which entries of the block `RuntimeMemory` claims at boot are taken and for which site, and through them the rows of each
//! site.
//!
//! A pool entry is claimed once for a hook site (`addr`, `len`, its context and policy): the entry is written ([`RelayEntry::write`]) and the caller patches the site with `jmp.l` to
//! [`RelayPool::thunk`]. The claim and the patch stay for the session. The owners of the site are the rows of its list ([`SiteRows`]): [`RelayPool::occupy`] puts a row in at its place of the
//! callback order, [`RelayPool::vacate`] takes the rows of an owner out. The block is the entries and, behind them, the row cells ([`RowPool`]). The pool and the stub are found through the
//! image's info table (`relay_shared`, and `dkrt_mem`, the cell of the runtime's memory whose relay words `memory.toml` gives). The pool knows nothing of the installer.
//!
//! [`RelayPool::locate`] is the only constructor.

use super::entry::RelayEntry;
use super::row_pool::RowPool;
use super::site_rows::SiteRows;
use crate::package::loader::cf_code::word;
use crate::package::loader::tail_build::TailBuild;
use crate::package::provider_rows::SortKey;
use core::num::NonZeroU32;
use dkheader::RelayPolicy;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_sdk::{E_MISSING, E_PLAN_FIT, E_PLAN_OWNER, E_RANGE};

/// The offsets of the relay base and length in the cell `dkrt_mem`: `relay_base` and `relay_len` of the `[cell]` table of runtime/core/memory.toml. Nothing generates code from that
/// file (the runtime's struct is checked against it by a test, as these two are in `pool/tests.rs`).
const CELL_RELAY_BASE: u32 = 20;
const CELL_RELAY_LEN: u32 = 24;
/// Entries of a pool at most (`[limits.format] relay_sites`).
const ENTRIES_MAX: usize = dkheader::RELAY_SITES as usize;
/// Bytes of the whole block: the entries, then the row cells (`RuntimeMemory` claims this much).
pub(crate) const BLOCK_BYTES: u32 = dkheader::RELAY_SITES * dkheader::RELAY_ENTRY_BYTES
    + dkheader::RELAY_ROWS * dkheader::RELAY_ROW_BYTES;

/// An entry of the pool, by its place in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct EntryId(u8);

/// The site an entry was claimed for (`None`: free).
#[derive(Clone, Copy)]
struct Claim {
    addr: NonZeroU32,
    len: u32,
    /// The context of the code at the site (`dkheader::CTX_*`): the park gate of a stop waits for a task site.
    ctx: u8,
    policy: RelayPolicy,
}

/// The stored form of a claim: plain integers only, with 0 as the free value of each field. The loader's static must stay zero-initialised (`.bss`), and the niche that rustc picks for an
/// `Option` is its own choice, so the pool never holds an `Option` or an enum: `addr` 0 is a free slot, `policy` is the word of [`RelayPolicy`]. [`RelayPool::claim_at`] decodes it.
#[derive(Clone, Copy)]
struct Slot {
    addr: u32,
    len: u16,
    ctx: u8,
    policy: u8,
}

const FREE: Slot = Slot {
    addr: 0,
    len: 0,
    ctx: 0,
    policy: 0,
};

/// The pool: where it is, where the stub is, one slot for each of its entries and the row cells. Every field is a plain integer or an array or struct of them, and the empty pool
/// ([`RelayPool::EMPTY`]) is all zero: `base` 0 is a pool that is not located.
pub(crate) struct RelayPool {
    base: u32,
    entries: usize,
    shared: u32,
    slots: [Slot; ENTRIES_MAX],
    rows: RowPool,
}

impl RelayPool {
    /// The pool that is not located: all zero, no entry, every verb finds nothing.
    pub(crate) const EMPTY: RelayPool = RelayPool {
        base: 0,
        entries: 0,
        shared: 0,
        slots: [FREE; ENTRIES_MAX],
        rows: RowPool::EMPTY,
    };

    /// Whether the pool was found (`locate`); the empty pool is not.
    pub(crate) fn is_located(&self) -> bool {
        self.base != 0
    }

    /// How many entries are free (no claim), for a host test.
    #[cfg(test)]
    pub(crate) fn free_count(&self) -> usize {
        (0..self.entries)
            .filter(|&i| self.slots[i].addr == 0)
            .count()
    }

    /// How many row cells are free, for a host test.
    #[cfg(test)]
    pub(crate) fn free_rows(&self) -> usize {
        self.rows.free()
    }

    /// The claim in slot `i`, `None` when it is free.
    fn claim_at(&self, i: usize) -> Option<Claim> {
        let s = self.slots[i];
        Some(Claim {
            addr: NonZeroU32::new(s.addr)?,
            len: s.len as u32,
            ctx: s.ctx,
            policy: RelayPolicy::from_byte(s.policy).unwrap_or_default(),
        })
    }

    /// The pool of the image that `p` runs on: the runtime's memory cell and the stub, from the info table. `E_MISSING` when the image has no stub, the runtime has no cell or the pool
    /// was not claimed; `E_RANGE` for a pool that is not 16-aligned.
    pub(crate) unsafe fn locate<P: PackagePlatform>(p: &P) -> Result<RelayPool, i32> {
        let cell = DevAddr::of_abi_addr(p.info(dkheader::name_hash("dkrt_mem"))).get();
        let shared = DevAddr::of_abi_addr(p.info(dkheader::name_hash("relay_shared"))).get();
        if cell == 0 || shared == 0 {
            return Err(E_MISSING);
        }
        Self::at(
            word(p, cell + CELL_RELAY_BASE),
            word(p, cell + CELL_RELAY_LEN),
            shared,
        )
    }

    /// The pool at `base` of `bytes` bytes and the stub at `shared`: what [`RelayPool::locate`] builds from the info table. The row cells are the last `RELAY_ROWS` of the block, the entries
    /// (as many as fit before them, at most `RELAY_SITES`) come first. Errors as `locate`.
    fn at(base: u32, bytes: u32, shared: u32) -> Result<RelayPool, i32> {
        let rows_bytes = dkheader::RELAY_ROWS * dkheader::RELAY_ROW_BYTES;
        let entries =
            (bytes.saturating_sub(rows_bytes) / RelayEntry::BYTES).min(dkheader::RELAY_SITES);
        let base = match NonZeroU32::new(base) {
            Some(base) if entries != 0 => base,
            _ => return Err(E_MISSING),
        };
        if base.get() & 15 != 0 {
            return Err(E_RANGE);
        }
        let entry_bytes = entries * RelayEntry::BYTES;
        Ok(RelayPool {
            base: base.get(),
            entries: entries as usize,
            shared,
            slots: [FREE; ENTRIES_MAX],
            rows: RowPool::at(base.get() + entry_bytes, bytes - entry_bytes),
        })
    }

    /// A pool of `entries` entries and the full row block at a given address for a host test of another owner, on a fake platform whose info table has no addresses for `locate` to read.
    #[cfg(test)]
    pub(crate) fn test_at(base: u32, entries: u32, shared: u32) -> Result<RelayPool, i32> {
        Self::at(
            base,
            entries * RelayEntry::BYTES + dkheader::RELAY_ROWS * dkheader::RELAY_ROW_BYTES,
            shared,
        )
    }

    fn entry(&self, id: EntryId) -> RelayEntry {
        RelayEntry::at(self.base + id.0 as u32 * RelayEntry::BYTES)
    }

    fn site_rows(&self, id: EntryId) -> SiteRows {
        SiteRows::of(self.entry(id))
    }

    /// The entry claimed for the site at `addr` of `len` bytes, whoever owns it.
    pub(crate) fn find(&self, addr: u32, len: u32) -> Option<EntryId> {
        (0..self.entries)
            .position(
                |i| matches!(self.claim_at(i), Some(c) if c.addr.get() == addr && c.len == len),
            )
            .map(|i| EntryId(i as u8))
    }

    /// Whether `len` bytes at `addr` overlap the site of a claim.
    pub(crate) fn overlaps(&self, addr: u32, len: u32) -> bool {
        let end = addr.wrapping_add(len);
        (0..self.entries)
            .filter_map(|i| self.claim_at(i))
            .any(|c| addr < c.addr.get() + c.len && c.addr.get() < end)
    }

    /// The entry that a hook at `addr` of `len` bytes joins: the claim of that very site (same address and length), the patch of which is in place. A site of the `Single` policy is
    /// joined only when nobody else owns a row of it (`leaving`, the record a reload is about to stop, does not count); `E_PLAN_OWNER` otherwise. `Ok(None)`: no claim of that site.
    unsafe fn joins<P: PackagePlatform>(
        &self,
        p: &P,
        addr: u32,
        len: u32,
        leaving: Option<u8>,
    ) -> Result<Option<EntryId>, i32> {
        let Some(id) = self.find(addr, len) else {
            return Ok(None);
        };
        let claim = self.claim_at(id.0 as usize).ok_or(E_MISSING)?;
        let rows = self.site_rows(id);
        let mine = leaving.map_or(0, |o| rows.count_of(p, &self.rows, o));
        if claim.policy == RelayPolicy::Single && rows.len(p, &self.rows) > mine {
            return Err(E_PLAN_OWNER);
        }
        Ok(Some(id))
    }

    /// The entry a hook at `addr` of `len` bytes joins, or `None` when it needs a claim of its own. As the plan made it: `can_take` has checked the batch, so this does not refuse.
    pub(crate) unsafe fn join<P: PackagePlatform>(
        &self,
        p: &P,
        addr: u32,
        len: u32,
        leaving: Option<u8>,
    ) -> Option<EntryId> {
        self.joins(p, addr, len, leaving).ok().flatten()
    }

    /// Whether the sites `requests` (address, length, policy) can all be served: a request for a site that is claimed joins its entry and costs none, the others each take a free one, and
    /// every request takes a row cell. `E_PLAN_OWNER` when a request overlaps a claim it does not join or a `Single` site has another owner, `E_PLAN_FIT` when the free entries are fewer than
    /// the new sites or the free cells (with those of `leaving`, which a reload gives back first) fewer than the rows. Nothing is written.
    pub(crate) unsafe fn can_take<P: PackagePlatform>(
        &self,
        p: &P,
        requests: impl Iterator<Item = (u32, u32)>,
        leaving: Option<u8>,
    ) -> Result<(), i32> {
        let (mut fresh, mut rows) = (0, 0);
        for (addr, len) in requests {
            rows += 1;
            if self.joins(p, addr, len, leaving)?.is_some() {
                continue;
            }
            if self.overlaps(addr, len) {
                return Err(E_PLAN_OWNER);
            }
            fresh += 1;
        }
        let free = (0..self.entries)
            .filter(|&i| self.slots[i].addr == 0)
            .count();
        let given = leaving.map_or(0, |o| self.rows_of(p, o));
        if fresh > free || rows > self.rows.free() + given {
            return Err(E_PLAN_FIT);
        }
        Ok(())
    }

    /// How many rows `owner` has over all sites.
    unsafe fn rows_of<P: PackagePlatform>(&self, p: &P, owner: u8) -> usize {
        (0..self.entries)
            .filter(|&i| self.slots[i].addr != 0)
            .map(|i| {
                self.site_rows(EntryId(i as u8))
                    .count_of(p, &self.rows, owner)
            })
            .sum()
    }

    /// Claim the lowest free entry for the site at `addr` of `len` bytes, in `ctx`, of `policy` (no row yet) and write it: the thunk, the descriptor and the tail built from the port file's
    /// recipe and the live site (`TailBuild`). Before the site is patched. `E_PLAN_FIT` when no entry is free, `E_RANGE` when the tail does not fit; nothing is claimed then.
    pub(crate) unsafe fn claim<P: PackagePlatform>(
        &mut self,
        p: &P,
        addr: u32,
        len: u32,
        ctx: u8,
        policy: RelayPolicy,
        tail: TailBuild,
    ) -> Result<EntryId, i32> {
        let site = NonZeroU32::new(addr).ok_or(E_RANGE)?;
        let i = (0..self.entries)
            .position(|i| self.slots[i].addr == 0)
            .ok_or(E_PLAN_FIT)?;
        let id = EntryId(i as u8);
        self.entry(id)
            .write(p, self.shared, policy, tail, site.get(), len)?;
        self.slots[i] = Slot {
            addr: site.get(),
            len: len as u16,
            ctx,
            policy: policy as u8,
        };
        Ok(id)
    }

    /// Put a row of `owner` with the callback `row` in the list of the claim `id`, at the place of `key` in the callback order. `E_MISSING` for an entry nobody claimed (it has no thunk, tail
    /// or site: nothing is written), `E_PLAN_FIT` when the row pool is full. The caller holds the rules of the site's context.
    pub(crate) unsafe fn occupy<P: PackagePlatform>(
        &mut self,
        p: &P,
        id: EntryId,
        owner: u8,
        key: SortKey,
        row: u32,
    ) -> Result<(), i32> {
        if self.slots[id.0 as usize].addr == 0 {
            return Err(E_MISSING);
        }
        self.site_rows(id)
            .insert(p, &mut self.rows, owner, key, row, 0)
    }

    /// Stop `owner`: its rows are taken out of every list (the stub continues through the tail when a list is empty) and their cells are free. The claims, the patches of the sites and the entries
    /// stay for a later owner. The caller holds the rules of the sites' contexts.
    pub(crate) unsafe fn vacate<P: PackagePlatform>(&mut self, p: &P, owner: u8) {
        let mut i = 0;
        while i < self.entries {
            if self.slots[i].addr != 0 {
                self.site_rows(EntryId(i as u8))
                    .remove_owner(p, &mut self.rows, owner);
            }
            i += 1;
        }
    }

    /// Whether `owner` has a row at a site in context `ctx` (any context for `None`).
    pub(crate) unsafe fn owned_by<P: PackagePlatform>(
        &self,
        p: &P,
        owner: u8,
        ctx: Option<u8>,
    ) -> bool {
        (0..self.entries)
            .filter_map(|i| Some((i, self.claim_at(i)?)))
            .filter(|(_, c)| ctx.map_or(true, |x| c.ctx == x))
            .any(|(i, _)| {
                self.site_rows(EntryId(i as u8))
                    .count_of(p, &self.rows, owner)
                    != 0
            })
    }

    /// The address of the thunk of the claim `id`: what the patched site jumps to.
    pub(crate) fn thunk(&self, id: EntryId) -> u32 {
        self.entry(id).thunk()
    }

    /// The owners of the rows of the claim `id` in list order, for a host test.
    #[cfg(test)]
    pub(crate) unsafe fn row_owners<P: PackagePlatform>(
        &self,
        p: &P,
        id: EntryId,
    ) -> std::vec::Vec<u8> {
        self.site_rows(id).walk(p, &self.rows)
    }
}

#[cfg(test)]
mod tests;
