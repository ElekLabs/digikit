//! The relay pool (docs/plans/site-relay.md sections 3.3 and 3.4): which entries of the block `RuntimeMemory` claims at boot are taken, by which site, and for which owner.
//!
//! A pool entry is claimed once for a hook site (`addr`, `len`): the entry is written ([`RelayEntry::write`]) and the caller patches the site with `jmp.l` to [`RelayPool::thunk`]. The claim
//! and the patch stay for the session. The owner of the site (a record) fills the row of the entry at its start ([`RelayPool::occupy`]) and clears it at its stop
//! ([`RelayPool::vacate`]); a later owner of the same site takes the claim over with a row write alone ([`RelayPool::takes_over`]). The pool and the stub are found through the image's
//! info table (`relay_shared`, and `dkrt_mem`, the cell of the runtime's memory whose relay words `memory.toml` gives). The pool knows nothing of the installer.
//!
//! The prototype takes one owner for a site, and the actions CONTINUE and RETURN. [`RelayPool::locate`] is the only constructor.

use super::entry::RelayEntry;
use crate::package::loader::cf_code::word;
use crate::package::loader::tail_build::TailBuild;
use core::num::NonZeroU32;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_sdk::{E_MISSING, E_PLAN_FIT, E_PLAN_OWNER, E_RANGE};

/// The offsets of the relay base and length in the cell `dkrt_mem`: `relay_base` and `relay_len` of the `[cell]` table of runtime/core/memory.toml. Nothing generates code from that
/// file (the runtime's struct is checked against it by a test, as these two are in `pool/tests.rs`).
const CELL_RELAY_BASE: u32 = 20;
const CELL_RELAY_LEN: u32 = 24;
/// Entries of a pool at most (`[limits.format] relay_sites`).
const ENTRIES_MAX: usize = dkheader::RELAY_SITES as usize;

/// An entry of the pool, by its place in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct EntryId(u8);

/// The site an entry was claimed for and the record that owns it now (`None`: it stopped, the patch and the entry stay).
#[derive(Clone, Copy)]
struct Claim {
    addr: NonZeroU32,
    len: u32,
    owner: Option<u8>,
}

/// The stored form of a claim: plain integers only, with 0 as the free value of each field. The loader's static must stay zero-initialised (`.bss`), and the niche that rustc picks for an
/// `Option` is its own choice, so the pool never holds an `Option`: `addr` 0 is a free slot, `owner` 0 is no owner and else the record plus one. [`RelayPool::claim_at`] decodes it.
#[derive(Clone, Copy)]
struct Slot {
    addr: u32,
    len: u16,
    owner: u8,
}

const FREE: Slot = Slot {
    addr: 0,
    len: 0,
    owner: 0,
};

/// The pool: where it is, where the stub is, and one slot for each of its entries. Every field is a plain integer or an array of them, and the empty pool ([`RelayPool::EMPTY`]) is all
/// zero: `base` 0 is a pool that is not located.
pub(crate) struct RelayPool {
    base: u32,
    entries: usize,
    shared: u32,
    slots: [Slot; ENTRIES_MAX],
}

impl RelayPool {
    /// The pool that is not located: all zero, no entry, every verb finds nothing.
    pub(crate) const EMPTY: RelayPool = RelayPool {
        base: 0,
        entries: 0,
        shared: 0,
        slots: [FREE; ENTRIES_MAX],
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

    /// The claim in slot `i`, `None` when it is free.
    fn claim_at(&self, i: usize) -> Option<Claim> {
        let s = self.slots[i];
        Some(Claim {
            addr: NonZeroU32::new(s.addr)?,
            len: s.len as u32,
            owner: s.owner.checked_sub(1),
        })
    }

    /// The pool of the image that `p` runs on: the runtime's memory cell and the stub, from the info table. `E_MISSING` when the image has no stub, the runtime has no cell or the pool
    /// was not claimed; `E_RANGE` for a pool that is not 16-aligned.
    pub(crate) unsafe fn locate<P: PackagePlatform>(p: &P) -> Result<RelayPool, i32> {
        let cell = p.info(dkheader::name_hash("dkrt_mem")) as usize as u32;
        let shared = p.info(dkheader::name_hash("relay_shared")) as usize as u32;
        if cell == 0 || shared == 0 {
            return Err(E_MISSING);
        }
        Self::at(
            word(p, cell + CELL_RELAY_BASE),
            word(p, cell + CELL_RELAY_LEN),
            shared,
        )
    }

    /// The pool at `base` of `bytes` bytes (as many entries as fit, at most `RELAY_SITES`) and the stub at `shared`: what [`RelayPool::locate`] builds from the info table. Errors as `locate`.
    fn at(base: u32, bytes: u32, shared: u32) -> Result<RelayPool, i32> {
        let entries = (bytes / RelayEntry::BYTES).min(dkheader::RELAY_SITES) as usize;
        let base = match NonZeroU32::new(base) {
            Some(base) if entries != 0 => base,
            _ => return Err(E_MISSING),
        };
        if base.get() & 15 != 0 {
            return Err(E_RANGE);
        }
        Ok(RelayPool {
            base: base.get(),
            entries,
            shared,
            slots: [FREE; ENTRIES_MAX],
        })
    }

    /// A pool at a given address for a host test of another owner, on a fake platform whose info table has no addresses for `locate` to read.
    #[cfg(test)]
    pub(crate) fn test_at(base: u32, bytes: u32, shared: u32) -> Result<RelayPool, i32> {
        Self::at(base, bytes, shared)
    }

    fn entry(&self, id: EntryId) -> RelayEntry {
        RelayEntry::at(self.base + id.0 as u32 * RelayEntry::BYTES)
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

    /// The entry that a hook at `addr` of `len` bytes takes over: the claim of that very site (same address and length) that nobody owns, or that `leaving` (the record a reload is about
    /// to stop) owns. The patch of the site is in place and the entry kept.
    pub(crate) fn takes_over(&self, addr: u32, len: u32, leaving: Option<u8>) -> Option<EntryId> {
        let id = self.find(addr, len)?;
        let claim = self.claim_at(id.0 as usize)?;
        (claim.owner.is_none() || claim.owner == leaving).then_some(id)
    }

    /// Whether the sites `requests` (address, length) can all be served: a request that takes an entry over costs none, the others each take a free one. `E_PLAN_OWNER` when a request
    /// overlaps a claim it does not take over, `E_PLAN_FIT` when the free entries are fewer than the others.
    pub(crate) fn can_take(
        &self,
        requests: impl Iterator<Item = (u32, u32)>,
        leaving: Option<u8>,
    ) -> Result<(), i32> {
        let mut fresh = 0;
        for (addr, len) in requests {
            if self.takes_over(addr, len, leaving).is_some() {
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
        if fresh > free {
            return Err(E_PLAN_FIT);
        }
        Ok(())
    }

    /// Claim the lowest free entry for the site at `addr` of `len` bytes (no owner yet) and write it: the thunk, the descriptor and the tail built from the port file's recipe and
    /// the live site (`TailBuild`). Before the site is patched. `E_PLAN_FIT` when no entry is free, `E_RANGE` when the tail does not fit; nothing is claimed then.
    pub(crate) unsafe fn claim<P: PackagePlatform>(
        &mut self,
        p: &P,
        addr: u32,
        len: u32,
        tail: TailBuild,
    ) -> Result<EntryId, i32> {
        let site = NonZeroU32::new(addr).ok_or(E_RANGE)?;
        let i = (0..self.entries)
            .position(|i| self.slots[i].addr == 0)
            .ok_or(E_PLAN_FIT)?;
        let id = EntryId(i as u8);
        self.entry(id)
            .write(p, self.shared, tail, site.get(), len)?;
        self.slots[i] = Slot {
            addr: site.get(),
            len: len as u16,
            owner: 0,
        };
        Ok(id)
    }

    /// Make `owner` the owner of the claim `id` and fill its row with the callback `row`. `E_MISSING` for an entry nobody claimed (it has no thunk, tail or site: its row is not written).
    /// The caller holds the interrupt mask.
    pub(crate) unsafe fn occupy<P: PackagePlatform>(
        &mut self,
        p: &P,
        id: EntryId,
        owner: u8,
        row: u32,
    ) -> Result<(), i32> {
        let slot = &mut self.slots[id.0 as usize];
        if slot.addr == 0 {
            return Err(E_MISSING);
        }
        slot.owner = owner + 1;
        self.entry(id).fill_row(p, row);
        Ok(())
    }

    /// Stop `owner`: the rows of its entries go to 0 (the stub continues through the tail) and the entries have no owner. The claims, the patches of the sites and the entries stay for a
    /// later owner. The caller holds the interrupt mask.
    pub(crate) unsafe fn vacate<P: PackagePlatform>(&mut self, p: &P, owner: u8) {
        let mut i = 0;
        while i < self.entries {
            let entry = self.entry(EntryId(i as u8));
            if matches!(self.claim_at(i), Some(c) if c.owner == Some(owner)) {
                self.slots[i].owner = 0;
                entry.clear_row(p);
            }
            i += 1;
        }
    }

    /// Whether `owner` owns an entry now.
    pub(crate) fn owned_by(&self, owner: u8) -> bool {
        (0..self.entries)
            .filter_map(|i| self.claim_at(i))
            .any(|c| c.owner == Some(owner))
    }

    /// The address of the thunk of the claim `id`: what the patched site jumps to.
    pub(crate) fn thunk(&self, id: EntryId) -> u32 {
        self.entry(id).thunk()
    }
}

#[cfg(test)]
mod tests;
