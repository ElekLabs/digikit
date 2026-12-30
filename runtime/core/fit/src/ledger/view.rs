//! The ledger as a check sees it: the stored pools and claims with some owners released, some pools pending and some wants added, without storing or copying any of it
//! (a copy of the pool table would sit on a ColdFire task stack).

use super::claim::Claim;
use super::pool::{Aggregate, Owner, OwnerId, Pool, PoolKey, ResourceDecl};
use super::report::PoolShort;
use super::{LedgerError, Want, MAX_CLAIMS, MAX_POOLS};

/// The consumer that [`ResourceLedger::fits`](super::ResourceLedger::fits) uses for "one new consumer": no real consumer has this id.
pub(super) const NEW_CONSUMER: OwnerId = OwnerId(u8::MAX);
const _: () = assert!(super::MAX_CONSUMERS <= u8::MAX as usize);

pub(super) struct View<'a> {
    claims: &'a [Option<Claim>; MAX_CLAIMS],
    pools: &'a [Option<Pool>; MAX_POOLS],
    released: &'a [OwnerId],
    /// Pools declared in the trial: slot `MAX_POOLS + k` is `pending[k]`, resolved when asked for.
    pending: &'a [(Owner, &'a ResourceDecl)],
    wants: &'a [(OwnerId, &'a [Want])],
}

impl<'a> View<'a> {
    pub(super) fn new(
        claims: &'a [Option<Claim>; MAX_CLAIMS],
        pools: &'a [Option<Pool>; MAX_POOLS],
        released: &'a [OwnerId],
        pending: &'a [(Owner, &'a ResourceDecl)],
        wants: &'a [(OwnerId, &'a [Want])],
    ) -> View<'a> {
        View {
            claims,
            pools,
            released,
            pending,
            wants,
        }
    }

    /// Slots to walk: the stored ones and one per pending pool.
    fn slots(&self) -> usize {
        MAX_POOLS + self.pending.len()
    }

    fn released(&self, owner: Owner) -> bool {
        matches!(owner, Owner::Package(o) if self.released.contains(&o))
    }

    /// The pool in slot `i` of the trial: a stored pool unless its owner is released, or a pending one.
    fn pool(&self, i: usize) -> Option<Pool> {
        if i < MAX_POOLS {
            return self.pools[i].filter(|p| !self.released(p.key.owner));
        }
        let (owner, r) = self.pending[i - MAX_POOLS];
        let key = PoolKey {
            owner,
            name: r.name,
        };
        Some(Pool {
            key,
            limit: r.limit,
            aggregate: r.aggregate,
            parent: r.draws_from.and_then(|k| self.find_before(k, i)),
            limit_kind: r.limit_kind,
            label: r.label,
        })
    }

    /// The slot of pool `key` among the slots before `end`.
    fn find_before(&self, key: PoolKey, end: usize) -> Option<usize> {
        (0..end).find(|&i| match i < MAX_POOLS {
            true => matches!(self.pool(i), Some(p) if p.key == key),
            false => {
                let (owner, r) = self.pending[i - MAX_POOLS];
                owner == key.owner && r.name == key.name
            }
        })
    }

    fn find(&self, key: PoolKey) -> Option<usize> {
        self.find_before(key, self.slots())
    }

    /// Whether the pending pools can be declared in order: each is new and draws from a pool declared before it, and the table has room for all.
    pub(super) fn declarable(&self) -> Result<(), LedgerError> {
        let free = (0..MAX_POOLS).filter(|&i| self.pool(i).is_none()).count();
        for (k, (owner, r)) in self.pending.iter().enumerate() {
            let at = MAX_POOLS + k;
            let key = PoolKey {
                owner: *owner,
                name: r.name,
            };
            if self.find_before(key, at).is_some() {
                return Err(LedgerError::Duplicate);
            }
            if r.draws_from
                .is_some_and(|p| self.find_before(p, at).is_none())
            {
                return Err(LedgerError::UnknownParent);
            }
        }
        if self.pending.len() > free {
            return Err(LedgerError::Full);
        }
        Ok(())
    }

    /// What `owner` would add to pool `key`.
    fn extra(&self, owner: OwnerId, key: PoolKey) -> u32 {
        let mut units = 0u32;
        for (_, ws) in self.wants.iter().filter(|(o, _)| *o == owner) {
            for w in ws.iter().filter(|w| w.pool == key) {
                units = units.saturating_add(w.units);
            }
        }
        units
    }

    /// The aggregate of the claims on pool `i`, with the wants added when `with_wants`.
    fn own(&self, i: usize, with_wants: bool) -> u32 {
        let pool = self.pool(i).unwrap();
        let mut sum = 0u32;
        let mut max = 0u32;
        let held = |c: &&Claim| c.pool() == i && !self.released.contains(&c.consumer());
        for c in self.claims.iter().flatten().filter(held) {
            sum = sum.saturating_add(c.units);
            max = max.max(c.units);
        }
        if with_wants {
            // an owner may hold several rows (its places): its addition counts once, on top of all of them
            for (k, (owner, _)) in self.wants.iter().enumerate() {
                let first = !self.wants[..k].iter().any(|(o, _)| o == owner);
                let extra = self.extra(*owner, pool.key);
                if !first || extra == 0 {
                    continue;
                }
                let has = self
                    .claims
                    .iter()
                    .flatten()
                    .filter(held)
                    .filter(|c| c.consumer() == *owner)
                    .fold(0u32, |n, c| n.saturating_add(c.units));
                sum = sum.saturating_add(extra);
                max = max.max(has.saturating_add(extra));
            }
        }
        match pool.aggregate {
            Aggregate::Sum => sum,
            Aggregate::Max { scale, voice } => voice.load(u32::from(scale), max),
        }
    }

    /// The value of pool `i`: its own value plus the value of every pool that draws from it. A parent is declared before its children, so the recursion ends.
    pub(super) fn value(&self, i: usize, with_wants: bool) -> u32 {
        let mut v = self.own(i, with_wants);
        for j in 0..self.slots() {
            if matches!(self.pool(j), Some(p) if p.parent == Some(i)) {
                v = v.saturating_add(self.value(j, with_wants));
            }
        }
        v
    }

    /// The same view without the last owner's wants: the state the last owner is checked against.
    fn without_last(&self) -> View<'a> {
        let n = self.wants.len().saturating_sub(1);
        View {
            claims: self.claims,
            pools: self.pools,
            released: self.released,
            pending: self.pending,
            wants: &self.wants[..n],
        }
    }

    /// The first consumer that holds units of pool `i` (key `key`): the claims first, in table order, then the owners of the wants (the last owner is the one that is short).
    fn holder(&self, i: usize, key: PoolKey) -> Option<OwnerId> {
        let held = self
            .claims
            .iter()
            .flatten()
            .find(|c| c.pool() == i && !self.released.contains(&c.consumer()))
            .map(|c| c.consumer());
        held.or_else(|| {
            self.wants
                .iter()
                .find(|(o, _)| self.extra(*o, key) > 0)
                .map(|(o, _)| *o)
        })
    }

    /// The first pool that the wants overflow. A pool already over its limit is named only when the wants add to it. The last owner of `wants` is the one
    /// that is checked, against what is left after the owners before it (they fit already): `need` is that owner's own addition and `free` what was left.
    pub(super) fn check(&self) -> Result<(), PoolShort> {
        for (_, ws) in self.wants {
            for w in ws.iter() {
                if self.find(w.pool).is_none() {
                    return Err(PoolShort {
                        pool: w.pool,
                        need: w.units,
                        free: 0,
                        holder: None,
                    });
                }
            }
        }
        let prior = self.without_last();
        for i in 0..self.slots() {
            let Some(p) = self.pool(i) else { continue };
            let before = prior.value(i, true);
            let after = self.value(i, true);
            if after > p.limit && after > before {
                return Err(PoolShort {
                    pool: p.key,
                    need: after - before,
                    free: p.limit.saturating_sub(before),
                    holder: prior.holder(i, p.key),
                });
            }
        }
        Ok(())
    }
}
