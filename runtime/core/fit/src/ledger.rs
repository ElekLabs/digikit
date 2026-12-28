//! The resource ledger (docs/plans/runtime-contract-and-lifecycle.md, sections 6.5 and 7): counted capacity that the core and the services declare and that
//! consumers claim. A pool is `(owner, name hash)` with a limit, an aggregate and an optional parent it draws from; the ledger sums the claims and admits
//! or refuses them. It knows no resource by meaning: the DSP voice rule is two pools drawing from one (`Max` for the voices, `Sum` for the effects).
//!
//! Pure and fixed-size, like the rest of this crate. The planner asks [`ResourceLedger::fits`] from header tables before any code runs; the package
//! manager (RC2) claims on bring-up and releases on take-down. Nothing in the runtime uses it yet. The device-facing fit rule in `lib.rs` is unchanged.

use core::ptr::addr_of_mut;
use dkrt_sdk::{CLAIM_MAX, POOL_MAX, PROVIDER_MAX, REC_CEIL};

/// Most pools, a budget value of the runtime (`POOL_MAX` of runtime/core/abi.toml): the core pools, the pools of the services, and a platform pool for each hook site, slot and
/// table that a loaded service claims. Not tied to the CAPACITY reply, which carries `CAP_MAX` entries.
pub const MAX_POOLS: usize = POOL_MAX;
/// Most consumers: the loader's records (`dkrt_abi::REC_MAX`: the selectable modules plus the providers).
pub const MAX_CONSUMERS: usize = REC_CEIL + PROVIDER_MAX;
/// Most claims, a budget value (`CLAIM_MAX`): one row per (consumer, pool) pair that holds units. Far fewer than consumers times pools: a platform pool has one claimant, a
/// service pool a few modules. A claim that finds no row is `ClaimError::Full`, never a lost claim.
pub const MAX_CLAIMS: usize = CLAIM_MAX;
// a module holds at least the arena row of its record: the table has rows for every record and more
const _: () = assert!(MAX_CLAIMS >= 3 * REC_CEIL);

mod claim;
mod error;
mod pool;
mod report;
mod view;

pub use claim::Want;
pub use error::{ClaimError, FitError, LedgerError};
pub use pool::{Aggregate, Owner, OwnerId, PoolKey, ResourceDecl};
pub use report::{PoolReport, PoolShort};

use claim::Claim;
use pool::Pool;
use view::{View, NEW_CONSUMER};

/// The pools and the claims on them.
pub struct ResourceLedger {
    pools: [Option<Pool>; MAX_POOLS],
    claims: [Option<Claim>; MAX_CLAIMS],
}

impl Default for ResourceLedger {
    fn default() -> Self {
        ResourceLedger::new()
    }
}

impl ResourceLedger {
    pub const fn new() -> ResourceLedger {
        ResourceLedger {
            pools: [None; MAX_POOLS],
            claims: [None; MAX_CLAIMS],
        }
    }

    /// An empty ledger at `out`, with no copy of it on the stack (a ledger is 2.4 KB).
    ///
    /// # Safety
    /// `out` is valid for writes of a ledger.
    pub unsafe fn init(out: *mut ResourceLedger) {
        // slot by slot: a copy of a constant would be built on the stack first
        let pools = addr_of_mut!((*out).pools).cast::<Option<Pool>>();
        for i in 0..MAX_POOLS {
            pools.add(i).write(None);
        }
        let claims = addr_of_mut!((*out).claims).cast::<Option<Claim>>();
        for i in 0..MAX_CLAIMS {
            claims.add(i).write(None);
        }
    }

    fn find(&self, key: PoolKey) -> Option<usize> {
        (0..MAX_POOLS).find(|&i| matches!(self.pools[i], Some(p) if p.key == key))
    }

    /// Declares a pool of `owner` (`Owner::Core` or a package). Refuses a pool that exists and a parent that is not declared.
    pub fn declare(&mut self, owner: Owner, r: &ResourceDecl) -> Result<(), LedgerError> {
        declare_in(&mut self.pools, owner, r)
    }

    fn view<'a>(
        &'a self,
        released: &'a [OwnerId],
        pending: &'a [(Owner, &'a ResourceDecl)],
        wants: &'a [(OwnerId, &'a [Want])],
    ) -> View<'a> {
        View::new(&self.claims, &self.pools, released, pending, wants)
    }

    /// Whether `wants`, claimed by one new consumer, fit. Changes nothing. The first overflowing pool in declaration order is named.
    pub fn fits(&self, wants: &[Want]) -> Result<(), PoolShort> {
        self.view(&[], &[], &[(NEW_CONSUMER, wants)]).check()
    }

    /// Whether a bring-up fits, decided without changing anything: `pending` pools would be declared, the pools and claims of the `released` owners
    /// would be gone, and each owner of `wants` would claim its list (on top of what it holds, if it is not released). The first overflowing pool in
    /// declaration order is named; a pool that a want names and nobody declares is short with nothing free. A pending pool that exists, names an unknown
    /// parent or finds no slot is a [`FitError::Pool`]. Each owner appears at most once in `wants`; a released owner's pools are drawn from only by pools
    /// of released owners.
    pub fn fits_with(
        &self,
        pending: &[(Owner, &ResourceDecl)],
        released: &[OwnerId],
        wants: &[(OwnerId, &[Want])],
    ) -> Result<(), FitError> {
        let view = self.view(released, pending, wants);
        view.declarable().map_err(FitError::Pool)?;
        view.check().map_err(FitError::Short)
    }

    /// Claims `wants` for `consumer`, all or nothing. A consumer that claims a pool again adds to its claim.
    pub fn claim(&mut self, consumer: OwnerId, wants: &[Want]) -> Result<(), ClaimError> {
        self.claim_at(consumer, wants, 0)
    }

    /// [`Self::claim`] into the consumer's rows of `place` (`Claim::place`).
    fn claim_at(&mut self, consumer: OwnerId, wants: &[Want], place: u8) -> Result<(), ClaimError> {
        self.view(&[], &[], &[(consumer, wants)])
            .check()
            .map_err(ClaimError::Short)?;
        // room for the new (consumer, pool) rows first, so that a full table changes nothing
        let mut fresh = 0;
        for (k, w) in wants.iter().enumerate() {
            let i = self.find(w.pool).unwrap();
            let known = self.row_of(consumer, i, place).is_some();
            let earlier = wants[..k].iter().any(|e| e.pool == w.pool);
            if !known && !earlier {
                fresh += 1;
            }
        }
        if self.claims.iter().filter(|c| c.is_none()).count() < fresh {
            return Err(ClaimError::Full);
        }
        for w in wants {
            let i = self.find(w.pool).unwrap();
            match self.row_of(consumer, i, place) {
                Some(at) => {
                    if let Some(c) = self.claims[at].as_mut() {
                        c.units = c.units.saturating_add(w.units);
                    }
                }
                None => {
                    let slot = self.claims.iter().position(|c| c.is_none()).unwrap();
                    let mut row = Claim::new(consumer, i, w.units);
                    row.place = place;
                    self.claims[slot] = Some(row);
                }
            }
        }
        Ok(())
    }

    /// Returns every unit `consumer` claimed.
    pub fn release(&mut self, consumer: OwnerId) {
        for c in self.claims.iter_mut() {
            if matches!(c, Some(x) if x.consumer() == consumer) {
                *c = None;
            }
        }
    }

    /// The row of `consumer` on pool `i` at `place` (`Claim::place`).
    fn row_of(&self, consumer: OwnerId, i: usize, place: u8) -> Option<usize> {
        self.claims.iter().position(|c| {
            matches!(c, Some(c) if c.consumer() == consumer && c.pool() == i && c.place == place)
        })
    }

    /// What `consumer` holds: for each claim the pool, the units and the place (plus one, 0 for a count). The one walk over the claims for a reader.
    pub fn claims_of(&self, consumer: OwnerId) -> impl Iterator<Item = (PoolKey, u32, u8)> + '_ {
        self.claims
            .iter()
            .flatten()
            .filter(move |c| c.consumer() == consumer)
            .filter_map(|c| Some((self.pools[c.pool()]?.key, c.units, c.place)))
    }

    /// Who holds most of the pool `key`: the consumer and its units (of equals the lowest id), and how many others hold some.
    pub fn largest_holder(&self, key: PoolKey) -> Option<(OwnerId, u32, u32)> {
        let i = self.find(key)?;
        let mut best = None;
        let mut holders = 0u32;
        for id in 0..MAX_CONSUMERS {
            let consumer = OwnerId(id as u8);
            let mut units = 0u32;
            for c in self.claims.iter().flatten() {
                if c.pool() == i && c.consumer() == consumer {
                    units = units.saturating_add(c.units);
                }
            }
            if units != 0 {
                holders += 1;
                if best.is_none_or(|(_, most)| units > most) {
                    best = Some((consumer, units));
                }
            }
        }
        best.map(|(consumer, units)| (consumer, units, holders - 1))
    }

    /// Claims one unit of the pool `key` for `consumer` while it runs. `place` says which one it holds, plus one, and 0 for a resource that is only counted. A place
    /// the consumer holds already is nothing to do; a count adds to what the consumer holds.
    pub fn claim_place(
        &mut self,
        consumer: OwnerId,
        key: PoolKey,
        place: u8,
    ) -> Result<(), ClaimError> {
        let held = self.find(key).and_then(|i| self.row_of(consumer, i, place));
        if place != 0 && held.is_some() {
            return Ok(());
        }
        self.claim_at(consumer, &[Want::new(key, 1)], place)
    }

    /// Returns the unit [`Self::claim_place`] took. What the consumer does not hold (the pool is not declared, or its claims went back already) is nothing to do.
    pub fn release_place(&mut self, consumer: OwnerId, key: PoolKey, place: u8) {
        let held = self.find(key).and_then(|i| self.row_of(consumer, i, place));
        if let Some(at) = held {
            let row = &mut self.claims[at];
            if let Some(c) = row.as_mut() {
                c.units = c.units.saturating_sub(1);
                if c.units == 0 {
                    *row = None;
                }
            }
        }
    }

    /// Removes every pool of `owner`. Refused while a claim names one of them or another owner's pool draws from one.
    pub fn withdraw(&mut self, owner: Owner) -> Result<(), LedgerError> {
        let mine = |s: &Self, i: usize| matches!(s.pools[i], Some(p) if p.key.owner == owner);
        for i in 0..MAX_POOLS {
            if !mine(self, i) {
                continue;
            }
            if self.claims.iter().flatten().any(|c| c.pool() == i) {
                return Err(LedgerError::InUse);
            }
            if (0..MAX_POOLS)
                .any(|j| !mine(self, j) && matches!(self.pools[j], Some(p) if p.parent == Some(i)))
            {
                return Err(LedgerError::InUse);
            }
        }
        for i in 0..MAX_POOLS {
            if mine(self, i) {
                self.pools[i] = None;
            }
        }
        Ok(())
    }

    /// Whether a pool `key` is declared.
    pub fn has(&self, key: PoolKey) -> bool {
        self.find(key).is_some()
    }

    /// Removes the one pool `key` (a platform pool that no claim names any more). Refused while a claim names it or another pool draws from it; a pool that is not declared
    /// is nothing to do.
    pub fn retire(&mut self, key: PoolKey) -> Result<(), LedgerError> {
        let Some(i) = self.find(key) else {
            return Ok(());
        };
        if self.claims.iter().flatten().any(|c| c.pool() == i)
            || (0..MAX_POOLS).any(|j| matches!(self.pools[j], Some(p) if p.parent == Some(i)))
        {
            return Err(LedgerError::InUse);
        }
        self.pools[i] = None;
        Ok(())
    }

    /// Lowers the limit of the pool `key` by `by` units (saturating at 0): capacity that is lost until restart, a table row that is stuck. Claims that already hold units
    /// stay; the pool refuses a claim that adds to it while it is over its limit. A pool that is not declared is nothing to do.
    pub fn lower(&mut self, key: PoolKey, by: u32) {
        if let Some(p) = self.find(key).and_then(|i| self.pools[i].as_mut()) {
            p.limit = p.limit.saturating_sub(by);
        }
    }

    /// The figures of pool `i`: its limit, what is used and the largest piece (the largest claim of a `Max` pool, the free units of a `Sum` pool).
    fn figures(&self, i: usize) -> Option<PoolReport> {
        let p = self.pools[i]?;
        let used = self.view(&[], &[], &[]).value(i, false);
        let largest = match p.aggregate {
            Aggregate::Sum => p.limit.saturating_sub(used),
            Aggregate::Max { .. } => self
                .claims
                .iter()
                .flatten()
                .filter(|c| c.pool() == i)
                .map(|c| c.units)
                .max()
                .unwrap_or(0),
        };
        Some(PoolReport {
            pool: p.key,
            limit: p.limit,
            used,
            largest,
            limit_kind: p.limit_kind,
            label: p.label,
        })
    }

    /// The figures of the one pool `key`; `None` when it is not declared. No array of rows is built: a task of a small stack asks this.
    pub fn pool_report(&self, key: PoolKey) -> Option<PoolReport> {
        self.find(key).and_then(|i| self.figures(i))
    }

    /// The row of the pool in declaration slot `slot` (`None`: the slot is empty or outside the ledger). A paged reader walks the slots, `0..MAX_POOLS`, and keeps no table of rows.
    pub fn row_at(&self, slot: usize) -> Option<PoolReport> {
        if slot < MAX_POOLS {
            self.figures(slot)
        } else {
            None
        }
    }

    /// How the pool in declaration slot `slot` adds up and what it draws from: the scale of a `Max` pool (0 for a `Sum` pool) and the pool whose limit its value also counts
    /// against. `None`: the slot is empty.
    pub fn shape_at(&self, slot: usize) -> Option<(u32, Option<PoolKey>)> {
        let p = self.pools.get(slot).copied().flatten()?;
        let scale = match p.aggregate {
            Aggregate::Sum => 0,
            Aggregate::Max { scale } => scale,
        };
        let parent = p
            .parent
            .and_then(|i| self.pools[i])
            .map(|parent| parent.key);
        Some((scale, parent))
    }

    /// Writes one row per pool, in declaration slots, into `out`; the number of rows (at most `out.len()`).
    pub fn report(&self, out: &mut [PoolReport]) -> usize {
        let mut n = 0;
        for i in 0..MAX_POOLS {
            if n == out.len() {
                break;
            }
            if let Some(row) = self.figures(i) {
                out[n] = row;
                n += 1;
            }
        }
        n
    }
}

/// Declares `r` for `owner` in `pools`: the one rule of [`ResourceLedger::declare`] and of the trial of [`ResourceLedger::fits_with`].
fn declare_in(
    pools: &mut [Option<Pool>; MAX_POOLS],
    owner: Owner,
    r: &ResourceDecl,
) -> Result<(), LedgerError> {
    let find = |pools: &[Option<Pool>; MAX_POOLS], key: PoolKey| {
        (0..MAX_POOLS).find(|&i| matches!(pools[i], Some(p) if p.key == key))
    };
    let key = PoolKey {
        owner,
        name: r.name,
    };
    if find(pools, key).is_some() {
        return Err(LedgerError::Duplicate);
    }
    let parent = match r.draws_from {
        Some(k) => Some(find(pools, k).ok_or(LedgerError::UnknownParent)?),
        None => None,
    };
    let slot = (0..MAX_POOLS)
        .find(|&i| pools[i].is_none())
        .ok_or(LedgerError::Full)?;
    pools[slot] = Some(Pool {
        key,
        limit: r.limit,
        aggregate: r.aggregate,
        parent,
        limit_kind: r.limit_kind,
        label: r.label,
    });
    Ok(())
}

#[cfg(test)]
mod tests;
