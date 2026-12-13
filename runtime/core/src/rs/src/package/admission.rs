//! The rules the core applies to a package on top of the package graph (docs/plans/runtime-contract-and-lifecycle.md, RC2b-3a). The graph (`dkrt-lifecycle`) decides the
//! order, the unmet or incompatible needs and the cycles; `Manifest::admit` (`lifecycle/manifest.rs`) asks this file about each package in bring-up order, before anything of
//! it is placed, and a refusal is the package's verdict (`dkrt_abi::plan`, the codes and detail words the boot record and `LOADS` carry).
//!
//! - PackageHeader: the keys of every local kind of a service (machines, effects, a service's own kinds) have an owner (a row of the table, or an accepted provider's `KINDS`) and are
//!   unique across the packages admitted and inside each table (`key_refusal`, `E_PLAN_KEY`). One owner for a hook site, a slot or a table is no rule of this file: they are pools of
//!   the ledger that a service claims at load (`Reason::Short` names the holder).
//! - The counted resources (rows, record bytes, the DSP load) are no rule of this file: they are pools of the ledger that the manager judges (`plan_fit`), in the same bring-up order.
//!
//! The packages are judged in the order the manager brings them up (services first, then the modules by selection index), so what is admitted first wins a clash. A module
//! table is not ordered before the modules with keys for its kinds: a service owns a kind, and patchkit packs the need that orders a module after it.
use crate::package::handlers::ServiceTable;
use crate::package::loader::discover::is_runtime_service;
use dkheader::{tag, PackageHeader};
use dkrt_abi::plan::{Reason, Verdict};
use dkrt_sdk::{BOOT_ROWS, PROVIDER_MAX, REC_CEIL};

/// Whether the table `t` provides the service `service` (`PROVIDES`) and declares the local kind `kind` (`KINDS`): a kind belongs to the service its file provides.
fn provides_kind(t: &PackageHeader, service: u32, kind: u32) -> bool {
    let mut i = 0;
    let mut provides = false;
    while let Some(x) = t.words(tag::PROVIDES, i) {
        provides |= x.0 == service;
        i += 1;
    }
    let mut i = 0;
    while let Some(x) = t.words(tag::KINDS, i) {
        if provides && x.0 == kind {
            return true;
        }
        i += 1;
    }
    false
}

/// The refusal for the keys of `t` against `others` (the accepted modules and providers, or the live set of a run-time load), or `None`: a key `t` provides twice
/// or a key another table provides too, for any kind. One rule for every kind, for modules and providers (rule 8 of docs/plans/extension-model.md); a `None` entry
/// is skipped.
pub fn key_refusal(t: &PackageHeader, others: &[Option<&PackageHeader>]) -> Option<Reason> {
    if let Some(k) = t.first_repeat_key() {
        return Some(Reason::DuplicateKey(k.service, k.key));
    }
    let mut i = 0;
    while i < others.len() {
        if let Some(o) = others[i] {
            if let Some(k) = t.first_shared(o) {
                return Some(Reason::DuplicateKey(k.service, k.key));
            }
        }
        i += 1;
    }
    None
}

/// The refusal for the keys of `t`, if any: a group of keys for a local kind of a service that nobody owns (a row of the runtime's table, `t` itself, an accepted provider), or a key
/// that an accepted module (`done`, not index `skip_m`) or provider (`pdone`, not index `skip_p`) has too, or one that `t` has twice (`key_refusal`).
#[allow(clippy::too_many_arguments)]
fn keys_clash(
    services: &ServiceTable,
    t: &PackageHeader,
    mods: &[Option<PackageHeader>],
    done: &[bool; BOOT_ROWS],
    skip_m: usize,
    provs: &[Option<PackageHeader>],
    pdone: &[bool; PROVIDER_MAX],
    skip_p: usize,
) -> Option<Reason> {
    let mut gi = 0;
    while let Some(group) = t.group_ref(gi) {
        gi += 1;
        let (service, kind) = (group.service, group.kind);
        let mut owned = services.owner(service, kind).is_some() || provides_kind(t, service, kind);
        let mut p = 0;
        while p < provs.len() {
            if p != skip_p && pdone[p] {
                if let Some(tp) = &provs[p] {
                    owned |= provides_kind(tp, service, kind);
                }
            }
            p += 1;
        }
        if !owned {
            return Some(Reason::UnownedKind(service, kind));
        }
    }
    let mut others: [Option<&PackageHeader>; REC_CEIL + PROVIDER_MAX] =
        [None; REC_CEIL + PROVIDER_MAX];
    let mut i = 0;
    while i < mods.len() && i < BOOT_ROWS {
        if i != skip_m && done[i] {
            others[i] = mods[i].as_ref();
        }
        i += 1;
    }
    let mut p = 0;
    while p < provs.len() && p < PROVIDER_MAX {
        if p != skip_p && pdone[p] {
            others[BOOT_ROWS + p] = provs[p].as_ref();
        }
        p += 1;
    }
    key_refusal(t, &others)
}

/// The running state of an admission: which packages were admitted. The modules and providers are given by the caller, which keeps
/// their tables (`mods[k]` is the table of selection index `k`, `provs[j]` of provider `j`; `None`: no table the shared parser accepts).
pub struct Admission {
    done: [bool; BOOT_ROWS],
    pdone: [bool; PROVIDER_MAX],
}

impl Admission {
    /// An admission with nothing admitted.
    pub fn new() -> Admission {
        Admission {
            done: [false; BOOT_ROWS],
            pdone: [false; PROVIDER_MAX],
        }
    }

    /// Provider `j` counts as admitted without being judged: it is loaded already (a live admission).
    pub fn provider_is_there(&mut self, j: usize) {
        if j < PROVIDER_MAX {
            self.pdone[j] = true;
        }
    }

    /// The verdict of provider `j` against the providers admitted before it.
    pub fn judge_provider(
        &mut self,
        services: &ServiceTable,
        provs: &[Option<PackageHeader>],
        j: usize,
    ) -> Verdict {
        let v = self.provider_verdict(services, provs, j);
        self.pdone[j] = v.is_accepted();
        v
    }

    fn provider_verdict(
        &mut self,
        services: &ServiceTable,
        provs: &[Option<PackageHeader>],
        j: usize,
    ) -> Verdict {
        let t = match &provs[j] {
            Some(t) => t,
            None => return Verdict::Accepted,
        };
        // no service of the runtime's, and no row of the loaded table, is a provider's to take (a second provider of one name is the graph's: `Refusal::DuplicateService`)
        let mut k = 0;
        while let Some(x) = t.words(tag::PROVIDES, k) {
            k += 1;
            if is_runtime_service(x.0) || services.rows.iter().any(|r| r.name() == x.0) {
                // the name is held by the runtime, or by a row of its table: the one place of `core.services`
                return Verdict::Refused(Reason::Short(x.0, dkrt_abi::plan::POOL_SERVICES));
            }
        }
        if let Some(r) = keys_clash(
            services,
            t,
            &[],
            &[false; BOOT_ROWS],
            usize::MAX,
            provs,
            &self.pdone,
            j,
        ) {
            return Verdict::Refused(r);
        }
        Verdict::Accepted
    }

    /// The verdict of module `j` against the providers and the modules admitted before it.
    pub fn judge_module(
        &mut self,
        services: &ServiceTable,
        mods: &[Option<PackageHeader>],
        provs: &[Option<PackageHeader>],
        j: usize,
    ) -> Verdict {
        let v = self.module_verdict(services, mods, provs, j);
        self.done[j] = v.is_accepted();
        v
    }

    fn module_verdict(
        &mut self,
        services: &ServiceTable,
        mods: &[Option<PackageHeader>],
        provs: &[Option<PackageHeader>],
        j: usize,
    ) -> Verdict {
        let t = match &mods[j] {
            Some(t) => t,
            None => return Verdict::Accepted,
        };
        // the keys: an owner for the kind, and no key twice for a generic kind
        if let Some(r) = keys_clash(
            services,
            t,
            mods,
            &self.done,
            j,
            provs,
            &self.pdone,
            usize::MAX,
        ) {
            return Verdict::Refused(r);
        }
        Verdict::Accepted
    }
}

#[cfg(test)]
mod tests;
