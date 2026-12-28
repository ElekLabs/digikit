//! The edge to the ledger: package ids become owner ids here, and the claims of a bring-up are planned before anything is placed.

use super::bring_up::refused_need;
use super::refused::RefusedList;
use super::{LifecycleError, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::steps::Steps;
use crate::{PackageId, State, MAX_PACKAGES};
use dkrt_abi::provider::{Declarations, Status, Step};
use dkrt_fit::ledger::{
    Aggregate, ClaimError, FitError, LedgerError, Owner, OwnerId, PoolKey, ResourceDecl, Want,
    MAX_POOLS,
};

// A package id is a ledger consumer: the ledger must have a row for every record the loader can hold.
const _: () = assert!(dkrt_fit::ledger::MAX_CONSUMERS == dkrt_abi::REC_MAX);

pub(super) fn owner_id(p: PackageId) -> OwnerId {
    OwnerId(p.0)
}

impl<M, P, L, I, H> PackageManager<M, P, L, I, H>
where
    M: Manifest,
    P: PackageMemory,
    L: Linker,
    I: PackageInstaller,
    H: PackageCode,
{
    /// Declares the pools of `p`'s header: the platform pools it names that are not declared yet, then its own.
    pub(super) fn declare_resources(&mut self, p: PackageId) -> Result<(), LifecycleError> {
        for w in self.manifest.platform_claims(p) {
            let name = w.pool().name();
            if self.ledger.has(w.pool()) {
                continue;
            }
            // a hook site or a slot (one claimant) or a shared table: the firmware's own count
            let decl =
                ResourceDecl::new(name, self.manifest.platform_capacity(name), Aggregate::Sum)
                    .with_limit_kind(dkheader::limit_kind::SLOTS);
            self.ledger
                .declare(Owner::Core, &decl)
                .map_err(|error| LifecycleError::Ledger { package: p, error })?;
        }
        for r in self.manifest.resources(p) {
            self.ledger
                .declare(Owner::Package(owner_id(p)), r)
                .map_err(|error| LifecycleError::Ledger { package: p, error })?;
        }
        Ok(())
    }

    /// Claims `p`'s wants.
    pub(super) fn claim_wants(&mut self, p: PackageId) -> Result<(), LifecycleError> {
        self.ledger
            .claim(owner_id(p), self.manifest.wants(p))
            .map_err(|e| match e {
                ClaimError::Short(short) => LifecycleError::Short { package: p, short },
                ClaimError::Full => LifecycleError::Ledger {
                    package: p,
                    error: dkrt_fit::ledger::LedgerError::Full,
                },
            })
    }

    /// The package that provides the service named `service` (a name hash), when it is in the graph.
    fn package_providing(&self, service: u32) -> Option<PackageId> {
        (0..dkrt_abi::REC_MAX)
            .map(|i| PackageId(i as u8))
            .find(|&id| {
                self.graph
                    .node(id)
                    .and_then(|n| n.provides())
                    .is_some_and(|api| api.name() == service)
            })
    }

    /// The pool `pool` (a name hash) of the service `service`, when the service and `module` are both packages of the graph.
    fn pool_for(&self, service: u32, pool: u32, module: PackageId) -> Option<PoolKey> {
        self.graph.node(module)?;
        let p = self.package_providing(service)?;
        Some(PoolKey::new(Owner::Package(owner_id(p)), pool))
    }

    /// Claims one unit of the pool `pool` of the service `service` for `module`, which holds it from here on: what the device chooses while it runs and no record of
    /// the module claims (a send cell). `place` is which one, from 0. The unit goes back with the module's other claims.
    /// `None`: no such service is up, or no such module. `Some(Err)`: the pool's limit is spent.
    pub fn claim_for(
        &mut self,
        service: u32,
        pool: u32,
        module: PackageId,
        place: u8,
    ) -> Option<Result<(), ClaimError>> {
        let key = self.pool_for(service, pool, module)?;
        let claimed = self.ledger.claim_place(owner_id(module), key, place);
        if let Err(ClaimError::Short(short)) = claimed {
            self.spent = Some((module, short));
        }
        Some(claimed)
    }

    /// One `attach` call of `p`; a failure carries its reason ([`Self::attach_refusal`]).
    pub(super) fn attach_call(
        &mut self,
        p: PackageId,
        services: &[PackageId],
    ) -> Result<Step, LifecycleError> {
        self.spent = None;
        let attached = self.host.attach(p, services);
        attached.map_err(|status| self.attach_refusal(p, status))
    }

    /// Why the attach of `p` that answered `status` failed: the shortage its own run-time claim met during it, else the step's status.
    fn attach_refusal(&mut self, p: PackageId, status: Status) -> LifecycleError {
        if let Some((package, short)) = self.spent.take() {
            if package == p && status == dkrt_sdk::E_PLAN_FIT {
                return LifecycleError::Short { package, short };
            }
        }
        LifecycleError::Failed {
            package: p,
            entering: State::Active,
            status,
        }
    }

    /// Returns the unit [`Self::claim_for`] took. `false`: no such service or module.
    pub fn release_for(&mut self, service: u32, pool: u32, module: PackageId, place: u8) -> bool {
        let Some(key) = self.pool_for(service, pool, module) else {
            return false;
        };
        self.ledger.release_place(owner_id(module), key, place);
        true
    }

    /// Returns the claims of `p` and removes its pools, and the platform pools it named that nothing claims any more (a pool another package still claims stays). The graph takes a
    /// service down after its consumers, so no claim names its pools any more.
    pub(super) fn release_resources(&mut self, p: PackageId) {
        self.ledger.release(owner_id(p));
        let _ = self.ledger.withdraw(Owner::Package(owner_id(p)));
        for w in self.manifest.platform_claims(p) {
            let _ = self.ledger.retire(w.pool());
        }
    }

    /// Whether what `p`'s `start` declared is what its header says. Only the pools whose limit is decided at `start` (`limit_src` init) are declared there, and only
    /// their names are compared: every other pool takes its limit from the header, the profile or a table, so the service declares none of them.
    pub(super) fn declaration_matches(&self, p: PackageId, d: &Declarations) -> bool {
        let from_init = |name: u32| self.manifest.limit_from_init(p, name);
        d.resources().len()
            == self
                .manifest
                .resources(p)
                .iter()
                .filter(|r| from_init(r.name()))
                .count()
            && d.resources().iter().all(|&(name, _)| from_init(name))
    }

    /// The packages of `order` that the manifest admits (`Manifest::admit`: the rules of the core, owners, keys and capacity), in order. A package whose service was
    /// refused is not asked; a package it refuses is refused with its consumers, as in [`PackageManager::plan_fit`].
    pub(super) fn admit_order(&mut self, order: &Steps, refused: &mut RefusedList) -> Steps {
        let mut admitted = Steps::new();
        for &p in order.as_slice() {
            if let Some(service) = refused_need(&self.graph, p, refused) {
                refused.push(
                    p,
                    LifecycleError::NeedRefused {
                        package: p,
                        service,
                    },
                );
                continue;
            }
            match self.manifest.admit(p) {
                Ok(()) => admitted.push(p),
                Err(status) => refused.push(p, LifecycleError::Admission { package: p, status }),
            }
        }
        admitted
    }

    /// The fit plan of `order`, package by package in bring-up order, without touching the ledger: each package's pools and wants are added to those of the
    /// packages accepted before it and checked together ([`ResourceLedger::fits_with`]; the `released` owners' pools and claims count as returned). A
    /// package that does not fit is refused, and so are the packages that need a refused service. Of the rest, a service stays in the plan only if a
    /// root or a package that stays needs it: nothing is placed for a service whose consumers were all refused. Returns the packages to bring up, in
    /// order. A shortage names the package that tipped it; its `need` and `free` count the claims of all accepted packages together.
    pub(super) fn plan_fit(
        &self,
        order: &Steps,
        roots: &[PackageId],
        released: &[OwnerId],
        refused: &mut RefusedList,
    ) -> Steps {
        const FILLER: ResourceDecl = ResourceDecl::new(0, 0, Aggregate::Sum);
        // the platform pools that the packages of the plan claim and the ledger does not have yet: each once, declared when the first package that claims it is planned
        let mut platform = [FILLER; MAX_POOLS];
        let mut nplatform = 0;
        for &p in order.as_slice() {
            for w in self.manifest.platform_claims(p) {
                let name = w.pool().name();
                if !self.ledger.has(w.pool())
                    && nplatform < MAX_POOLS
                    && !platform[..nplatform].iter().any(|d| d.name() == name)
                {
                    platform[nplatform] = ResourceDecl::new(
                        name,
                        self.manifest.platform_capacity(name),
                        Aggregate::Sum,
                    )
                    .with_limit_kind(dkheader::limit_kind::SLOTS);
                    nplatform += 1;
                }
            }
        }
        let mut pending = [(Owner::Core, &FILLER); MAX_POOLS];
        let mut pools = 0;
        let mut wants: [(OwnerId, &[Want]); MAX_PACKAGES] = [(OwnerId(0), &[]); MAX_PACKAGES];
        let mut owners = 0;
        let mut fitted = Steps::new();
        for &p in order.as_slice() {
            if let Some(service) = refused_need(&self.graph, p, refused) {
                refused.push(
                    p,
                    LifecycleError::NeedRefused {
                        package: p,
                        service,
                    },
                );
                continue;
            }
            let own_pools = self.manifest.resources(p);
            // the platform pools it claims that no earlier package of the plan declared
            let mut fresh = [None; MAX_POOLS];
            let mut nfresh = 0;
            for w in self.manifest.platform_claims(p) {
                let name = w.pool().name();
                let declared = pending[..pools]
                    .iter()
                    .any(|(o, d)| *o == Owner::Core && d.name() == name);
                let known = platform[..nplatform].iter().find(|d| d.name() == name);
                if let (false, Some(decl), true) = (declared, known, nfresh < MAX_POOLS) {
                    if !fresh[..nfresh]
                        .iter()
                        .any(|d: &Option<&ResourceDecl>| d.is_some_and(|d| d.name() == name))
                    {
                        fresh[nfresh] = Some(decl);
                        nfresh += 1;
                    }
                }
            }
            if pools + nfresh + own_pools.len() > MAX_POOLS {
                refused.push(
                    p,
                    LifecycleError::Ledger {
                        package: p,
                        error: LedgerError::Full,
                    },
                );
                continue;
            }
            let before = pools;
            for r in fresh[..nfresh].iter().flatten() {
                pending[pools] = (Owner::Core, *r);
                pools += 1;
            }
            for r in own_pools {
                pending[pools] = (Owner::Package(owner_id(p)), r);
                pools += 1;
            }
            wants[owners] = (owner_id(p), self.manifest.wants(p));
            owners += 1;
            match self
                .ledger
                .fits_with(&pending[..pools], released, &wants[..owners])
            {
                Ok(()) => fitted.push(p),
                Err(e) => {
                    pools = before;
                    owners -= 1;
                    refused.push(
                        p,
                        match e {
                            FitError::Short(short) => LifecycleError::Short { package: p, short },
                            FitError::Pool(error) => LifecycleError::Ledger { package: p, error },
                        },
                    );
                }
            }
        }
        let mut stays = Steps::new();
        for &p in fitted.as_slice().iter().rev() {
            if roots.contains(&p) || self.graph.consumers_of(p).any(|c| stays.contains(c)) {
                stays.push(p);
            }
        }
        let mut plan = Steps::new();
        for &p in fitted.as_slice() {
            if stays.contains(p) {
                plan.push(p);
            }
        }
        plan
    }
}
