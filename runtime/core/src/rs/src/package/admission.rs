//! The rules the core applies to a package on top of the package graph (docs/plans/runtime-contract-and-lifecycle.md, RC2b-3a). The graph (`dkrt-lifecycle`) decides the
//! order, the unmet or incompatible needs and the cycles; `Manifest::admit` (`lifecycle/manifest.rs`) asks this file about each package in bring-up order, before anything of
//! it is placed, and a refusal is the package's verdict (`dkrt_abi::plan`, the codes and detail words the boot record and `LOADS` carry).
//!
//! - PackageHeader: the keys of every local kind of a service (machines, effects, a service's own kinds) have an owner (a row of the table, or an accepted provider's `KINDS`) and are
//!   unique across the packages admitted and inside each table (`key_refusal`, `E_PLAN_KEY`). One owner for a hook site, a slot or a table is no rule of this file: they are pools of
//!   the ledger that a service claims at load (`Reason::Short` names the holder).
//! - Fit: the table's `USES` (machine, parameter and page rows, the record block, the DSP cost) against the capacity the packages admitted before left, with the same function
//!   the menu uses (`dkrt_fit::fits_now` and `take`; the ledger's pools replace it in RC3). The DSP load is `max(per-voice machine cost) * voices + sum(effect costs)` against the
//!   headroom of the device profile; the capacity's DSP entry keeps the running maximum and the sum. A package that takes the load over the headroom is refused with
//!   `Reason::Fit(CAPK_DSP_COST)`.
//! - A provider takes no module record (`take_fit` with `record` false), and no service of the runtime's is a provider's to take.
//!
//! The packages are judged in the order the manager brings them up (services first, then the modules by selection index), so what is admitted first wins a clash. A module
//! table is not ordered before the modules with keys for its kinds: a service owns a kind, and patchkit packs the need that orders a module after it.
use crate::package::handlers::ServiceTable;
use crate::package::loader::discover::is_runtime_service;
use dkheader::{tag, PackageHeader};
use dkrt_abi::plan::{Reason, Verdict};
use dkrt_fit as fit;
use dkrt_sdk::{DkrtCap, CAP_MAX, PROVIDER_MAX, SEL_MAX};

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

/// The needs of a module, as the fit function counts them.
fn needs_of_uses(t: &PackageHeader) -> fit::Needs {
    let rb = t.record_bytes();
    fit::Needs {
        machine_rows: t.machine_rows(),
        param_rows: t.param_rows(),
        page_rows: t.page_rows(),
        dsp_cost_voice: t.dsp_cost_voice(),
        dsp_cost_fx: t.dsp_cost_fx(),
        arena: if rb != 0 {
            dkheader::arena_block(rb).unwrap_or(u32::MAX)
        } else {
            0
        },
        ..fit::Needs::default()
    }
}

/// Fit `t`'s uses against `caps` and take them. A provider takes no module record: the module and selection entries are left as they were.
fn take_fit(t: &PackageHeader, caps: &mut [DkrtCap], record: bool) -> Option<u8> {
    let mut saved = [DkrtCap {
        kind: 0,
        limit: 0,
        used: 0,
        largest: 0,
    }; 2];
    let mut at = [usize::MAX; 2];
    if !record {
        let mut s = 0;
        let mut c = 0;
        while c < caps.len() {
            let k = caps[c].kind;
            if (k == dkrt_sdk::proto::CAPK_MODULES as u32
                || k == dkrt_sdk::proto::CAPK_SELECTION as u32)
                && s < 2
            {
                saved[s] = caps[c];
                at[s] = c;
                s += 1;
                // room for the record the fit function counts
                caps[c].limit = caps[c].limit.saturating_add(1);
            }
            c += 1;
        }
    }
    let n = needs_of_uses(t);
    let short = fit::fits_now(&n, caps).map(|s| s.kind);
    if short.is_none() {
        fit::take(&n, caps);
    }
    let mut s = 0;
    while s < 2 {
        if at[s] != usize::MAX {
            caps[at[s]] = saved[s];
        }
        s += 1;
    }
    short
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
    done: &[bool; SEL_MAX],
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
    let mut others: [Option<&PackageHeader>; SEL_MAX + PROVIDER_MAX] =
        [None; SEL_MAX + PROVIDER_MAX];
    let mut i = 0;
    while i < mods.len() && i < SEL_MAX {
        if i != skip_m && done[i] {
            others[i] = mods[i].as_ref();
        }
        i += 1;
    }
    let mut p = 0;
    while p < provs.len() && p < PROVIDER_MAX {
        if p != skip_p && pdone[p] {
            others[SEL_MAX + p] = provs[p].as_ref();
        }
        p += 1;
    }
    key_refusal(t, &others)
}

/// The running state of an admission: the capacity the packages admitted so far left, and which ones they are. The modules and providers are given by the caller, which keeps
/// their tables (`mods[k]` is the table of selection index `k`, `provs[j]` of provider `j`; `None`: no table the shared parser accepts).
pub struct Admission {
    caps: [DkrtCap; CAP_MAX],
    ncaps: usize,
    done: [bool; SEL_MAX],
    pdone: [bool; PROVIDER_MAX],
}

impl Admission {
    /// An admission against `caps` (`dkrt_capacity`, as the caller adjusted it), with nothing admitted.
    pub fn new(caps: &[DkrtCap]) -> Admission {
        let mut a = Admission {
            caps: [DkrtCap {
                kind: 0,
                limit: 0,
                used: 0,
                largest: 0,
            }; CAP_MAX],
            ncaps: caps.len().min(CAP_MAX),
            done: [false; SEL_MAX],
            pdone: [false; PROVIDER_MAX],
        };
        a.caps[..a.ncaps].copy_from_slice(&caps[..a.ncaps]);
        a
    }

    /// Provider `j` counts as admitted without being judged or taking capacity: it is loaded already (a live admission).
    pub fn provider_is_there(&mut self, j: usize) {
        if j < PROVIDER_MAX {
            self.pdone[j] = true;
        }
    }

    /// The DSP load of the admitted packages and the largest per-voice machine cost among them: the DSP entry of the capacity.
    pub fn dsp_load(&self) -> (u32, u32) {
        let mut c = 0;
        while c < self.ncaps {
            if self.caps[c].kind == dkrt_sdk::proto::CAPK_DSP_COST as u32 {
                return (self.caps[c].used, self.caps[c].largest);
            }
            c += 1;
        }
        (0, 0)
    }

    /// The verdict of provider `j` against the providers admitted before it. An admitted provider takes its share of the capacity.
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
            &[false; SEL_MAX],
            usize::MAX,
            provs,
            &self.pdone,
            j,
        ) {
            return Verdict::Refused(r);
        }
        match take_fit(t, &mut self.caps[..self.ncaps], false) {
            Some(kind) => Verdict::Refused(Reason::Fit(kind)),
            None => Verdict::Accepted,
        }
    }

    /// The verdict of module `j` against the providers and the modules admitted before it. An admitted module takes its share of the capacity.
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
        match take_fit(t, &mut self.caps[..self.ncaps], true) {
            Some(kind) => Verdict::Refused(Reason::Fit(kind)),
            None => Verdict::Accepted,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::fixture_provider::{table, Nothing};
    use dkheader::{name_hash, write_table, Claim, Group, KindDecl, Pair, Table};
    use dkheader::{
        KIND_EFFECT, KIND_MACHINE, POOL_DSP_COST_FX, POOL_DSP_COST_VOICE, POOL_MACHINE_ROWS,
        SERVICE_EFFECT, SERVICE_MACHINE,
    };
    use dkrt_sdk::proto::*;
    use dkrt_sdk::{E_PLAN_FIT, E_PLAN_KEY, E_PLAN_KIND};
    use std::vec;
    use std::vec::Vec;

    /// The services of the runtime's tables: the machines service, which owns the machine kind, and the fx service, which owns the effect kind.
    fn services() -> ServiceTable {
        table(std::vec![
            Nothing::owning("machines", &[(KIND_MACHINE, 0x6c)]).handle(),
            Nothing::owning("fx", &[(KIND_EFFECT, 0x1a4)]).handle(),
        ])
    }

    fn bytes(t: &Table) -> Vec<u8> {
        let mut b = vec![0u8; dkheader::table_size(t)];
        write_table(t, &mut b).unwrap();
        b
    }

    /// A claim of `count` on `pool` (owner hash, name hash).
    fn claim(pool: (u32, u32), count: u32) -> Claim {
        Claim {
            owner: pool.0,
            resource: pool.1,
            count,
        }
    }

    /// A group of `keys` for the local `kind` of the service `service` (`dkheader::SERVICE_*`).
    fn grp(service: u32, kind: u32, keys: &[u32]) -> Group<'_> {
        Group {
            service,
            kind,
            keys,
        }
    }

    /// A group of `keys` for the local `kind` of `service`.
    fn grp_of<'a>(service: &str, kind: u32, keys: &'a [u32]) -> Group<'a> {
        Group {
            service: name_hash(service),
            kind,
            keys,
        }
    }

    fn caps() -> Vec<DkrtCap> {
        let c = |kind: u8, limit: u32| DkrtCap {
            kind: kind as u32,
            limit,
            used: 0,
            largest: limit,
        };
        vec![
            c(CAPK_MODULES, 8),
            c(CAPK_SELECTION, 8),
            c(CAPK_MACHINE_ROWS, 4),
            c(CAPK_PARAM_ROWS, 16),
            c(CAPK_PAGE_ROWS, 8),
            c(CAPK_STAGE, 65536),
            c(CAPK_ARENA, 1 << 20),
        ]
    }

    /// The capacity of a device with 4 voices and a DSP headroom of 1000 instructions per block.
    fn dsp_caps() -> Vec<DkrtCap> {
        let mut c = caps();
        c.push(DkrtCap {
            kind: CAPK_DSP_COST as u32,
            limit: 1000,
            used: 0,
            largest: 0,
        });
        c.push(DkrtCap {
            kind: CAPK_DSP_VOICES as u32,
            limit: 4,
            used: 0,
            largest: 0,
        });
        c
    }

    /// What the admission said, by selection index and provider index.
    struct Plan {
        verdicts: [Verdict; SEL_MAX],
        provider_verdicts: [Verdict; PROVIDER_MAX],
        dsp_load: (u32, u32),
    }

    /// The providers in index order, then the modules in index order: the order of a bring-up of a graph with no needs.
    fn admit(mods: &[Option<Vec<u8>>], provs: &[Option<Vec<u8>>], c: Vec<DkrtCap>) -> Plan {
        let services = services();
        fn parse(t: &[Option<Vec<u8>>]) -> Vec<Option<PackageHeader<'_>>> {
            t.iter()
                .map(|t| t.as_ref().map(|b| PackageHeader::parse(b).unwrap()))
                .collect()
        }
        let (mods, provs) = (parse(mods), parse(provs));
        let mut a = Admission::new(&c);
        let mut p = Plan {
            verdicts: [Verdict::Accepted; SEL_MAX],
            provider_verdicts: [Verdict::Accepted; PROVIDER_MAX],
            dsp_load: (0, 0),
        };
        for j in 0..provs.len() {
            p.provider_verdicts[j] = a.judge_provider(&services, &provs, j);
        }
        for j in 0..mods.len() {
            p.verdicts[j] = a.judge_module(&services, &mods, &provs, j);
        }
        p.dsp_load = a.dsp_load();
        p
    }

    fn run(tables: &[Option<Vec<u8>>]) -> Plan {
        admit(tables, &[], caps())
    }

    fn run_with(tables: &[Option<Vec<u8>>], c: Vec<DkrtCap>) -> Plan {
        admit(tables, &[], c)
    }

    fn run_p(mods: &[Option<Vec<u8>>], provs: &[Option<Vec<u8>>]) -> Plan {
        admit(mods, provs, caps())
    }

    const KEEP: Table<'static> = Table {
        needs: &[],
        platform_needs: &[],
        claims: &[],
        groups: &[],
        kinds: &[],
        slots: &[],
        hooks: &[],
        exports: &[],
        resources: &[],
        provides: &[],
        bind: &[],
        fw: &[],
        names: &[],
        sites: &[],
        callback_order: None,
        service_imports: &[],
        payloads: &[],
        labels: &[],
    };

    #[test]
    fn a_module_with_no_table_is_accepted_and_takes_nothing() {
        let p = run(&[None, Some(bytes(&KEEP)), None]);
        assert_eq!(p.verdicts[..3], [Verdict::Accepted; 3]);
        assert_eq!(p.dsp_load, (0, 0));
    }

    #[test]
    fn no_service_of_the_runtime_nor_a_row_of_its_table_is_a_providers_to_take() {
        let rt = Table {
            provides: &[Pair {
                a: name_hash("runtime"),
                b: 0,
            }],
            ..KEEP
        };
        let p = run_p(&[], &[Some(bytes(&rt))]);
        let short = Verdict::Refused(Reason::Short(
            name_hash("runtime"),
            dkrt_abi::plan::POOL_SERVICES,
        ));
        assert_eq!(p.provider_verdicts[0], short);
        assert_eq!(p.provider_verdicts[0].result(), E_PLAN_FIT);
        // a service of a row of the loaded table is as much the table's
        let rows = Table {
            provides: &[Pair {
                a: name_hash("machines"),
                b: 0,
            }],
            ..KEEP
        };
        assert_eq!(
            run_p(&[], &[Some(bytes(&rows))]).provider_verdicts[0],
            Verdict::Refused(Reason::Short(
                name_hash("machines"),
                dkrt_abi::plan::POOL_SERVICES
            ))
        );
        // a service that is a service file's (no row of the table, and not the runtime's) is
        let lfo = Table {
            provides: &[Pair {
                a: name_hash("lfo"),
                b: 0,
            }],
            ..KEEP
        };
        assert_eq!(
            run_p(&[], &[Some(bytes(&lfo))]).provider_verdicts[0],
            Verdict::Accepted
        );
    }

    #[test]
    fn a_provider_that_is_there_is_not_judged_again_and_takes_no_capacity() {
        // a provider of a service the service table has a row for: a boot's judgment refuses it, a live admission keeps it
        let provider = bytes(&Table {
            provides: &[Pair {
                a: name_hash("machines"),
                b: 0,
            }],
            claims: &[claim(POOL_MACHINE_ROWS, 3)],
            ..KEEP
        });
        let two = bytes(&Table {
            claims: &[claim(POOL_MACHINE_ROWS, 2)],
            ..KEEP
        });
        let services = services();
        let (p, m) = (
            [Some(PackageHeader::parse(&provider).unwrap())],
            [Some(PackageHeader::parse(&two).unwrap())],
        );
        let c = caps();
        let mut boot = Admission::new(&c);
        assert_eq!(
            boot.judge_provider(&services, &p, 0),
            Verdict::Refused(Reason::Short(
                name_hash("machines"),
                dkrt_abi::plan::POOL_SERVICES
            ))
        );
        let mut live = Admission::new(&c);
        live.provider_is_there(0);
        assert_eq!(
            live.judge_module(&services, &m, &p, 0),
            Verdict::Accepted,
            "the provider's 3 of the 4 rows are in the capacity already, not taken again"
        );
    }

    #[test]
    fn keys_for_a_kind_nobody_owns_are_refused_and_a_provider_of_the_service_makes_the_kind_owned()
    {
        let ks = [5u32];
        let unowned = Table {
            groups: &[grp_of("a", 90, &ks)],
            ..KEEP
        };
        let p = run(&[Some(bytes(&unowned))]);
        assert_eq!(
            p.verdicts[0],
            Verdict::Refused(Reason::UnownedKind(name_hash("a"), 90))
        );
        assert_eq!(p.verdicts[0].result(), E_PLAN_KIND);
        // a service of the table owns the machine kind
        let ms = [0x100u32];
        let owned = Table {
            groups: &[grp(SERVICE_MACHINE, KIND_MACHINE, &ms)],
            ..KEEP
        };
        assert_eq!(run(&[Some(bytes(&owned))]).verdicts[0], Verdict::Accepted);
        // the same number of another service's kind is not owned
        let other = Table {
            groups: &[grp_of("other", KIND_MACHINE, &ms)],
            ..KEEP
        };
        assert_eq!(
            run(&[Some(bytes(&other))]).verdicts[0],
            Verdict::Refused(Reason::UnownedKind(name_hash("other"), KIND_MACHINE))
        );
        // a provider of the service that declares the kind owns it for the modules (the providers are judged first)
        let provider = Table {
            provides: &[Pair {
                a: name_hash("a"),
                b: 0,
            }],
            kinds: &[KindDecl {
                kind: 90,
                len: 16,
                entry: 8,
            }],
            ..KEEP
        };
        let p = run_p(&[Some(bytes(&unowned))], &[Some(bytes(&provider))]);
        assert_eq!(p.provider_verdicts[0], Verdict::Accepted);
        assert_eq!(p.verdicts[0], Verdict::Accepted);
        // a module that declares the kind provides no service: it owns nothing, so its own keys for the kind are refused
        let module_kinds = Table {
            kinds: &[KindDecl {
                kind: 90,
                len: 16,
                entry: 8,
            }],
            ..unowned
        };
        assert_eq!(
            run(&[Some(bytes(&module_kinds))]).verdicts[0],
            Verdict::Refused(Reason::UnownedKind(name_hash("a"), 90))
        );
    }

    #[test]
    fn a_machine_key_or_an_effect_id_in_two_modules_refuses_the_later_one() {
        let (ms, fs) = ([0x100u32, 0x200], [7u32]);
        let m = Table {
            groups: &[grp(SERVICE_MACHINE, KIND_MACHINE, &ms)],
            ..KEEP
        };
        let f = Table {
            groups: &[grp(SERVICE_EFFECT, KIND_EFFECT, &fs)],
            ..KEEP
        };
        // the same module twice, and another module with an effect id the first has
        let p = run(&[
            Some(bytes(&m)),
            Some(bytes(&m)),
            Some(bytes(&f)),
            Some(bytes(&f)),
        ]);
        let machines = name_hash("machines");
        assert_eq!(
            p.verdicts[..4],
            [
                Verdict::Accepted,
                Verdict::Refused(Reason::DuplicateKey(machines, 0x100)),
                Verdict::Accepted,
                Verdict::Refused(Reason::DuplicateKey(SERVICE_EFFECT, 7))
            ]
        );
        assert_eq!(p.verdicts[1].result(), E_PLAN_KEY);
        // one machine in common is enough, and the refused module keeps nothing for the next
        let share = [0x200u32, 0x300];
        let m2 = Table {
            groups: &[grp(SERVICE_MACHINE, KIND_MACHINE, &share)],
            ..KEEP
        };
        let p = run(&[Some(bytes(&m)), Some(bytes(&m2))]);
        assert_eq!(
            p.verdicts[1],
            Verdict::Refused(Reason::DuplicateKey(machines, 0x200))
        );
        // the same number for two kinds is no clash, and neither is the same local id in two modules (the keys derive from `<module>:<id>`)
        let same_number = Table {
            groups: &[grp(SERVICE_EFFECT, KIND_EFFECT, &ms)],
            ..KEEP
        };
        let p = run(&[Some(bytes(&m)), Some(bytes(&same_number))]);
        assert_eq!(p.verdicts[..2], [Verdict::Accepted; 2]);
        // and the same key of two services' kinds that share a local number is none either
        let a = Table {
            provides: &[Pair {
                a: name_hash("a"),
                b: 0,
            }],
            kinds: &[KindDecl {
                kind: 1,
                len: 16,
                entry: 8,
            }],
            ..KEEP
        };
        let b = Table {
            provides: &[Pair {
                a: name_hash("b"),
                b: 0,
            }],
            kinds: &[KindDecl {
                kind: 1,
                len: 16,
                entry: 8,
            }],
            ..KEEP
        };
        let ua = Table {
            groups: &[grp_of("a", 1, &ms)],
            ..KEEP
        };
        let ub = Table {
            groups: &[grp_of("b", 1, &ms)],
            ..KEEP
        };
        let p = run_p(
            &[Some(bytes(&ua)), Some(bytes(&ub))],
            &[Some(bytes(&a)), Some(bytes(&b))],
        );
        assert_eq!(p.verdicts[..2], [Verdict::Accepted; 2]);
    }

    #[test]
    fn the_keys_of_a_provider_are_judged_like_the_keys_of_a_module() {
        let ks = [5u32];
        let svc = |n: &str| {
            [Pair {
                a: name_hash(n),
                b: 0,
            }]
        };
        let (pa, pb) = (svc("a"), svc("b"));
        let kind = [KindDecl {
            kind: 7,
            len: 16,
            entry: 8,
        }];
        // a provider with keys for a kind nobody owns
        let unowned = Table {
            provides: &pa,
            groups: &[grp_of("zzz", 90, &ks)],
            ..KEEP
        };
        let p = run_p(&[], &[Some(bytes(&unowned))]);
        assert_eq!(
            p.provider_verdicts[0],
            Verdict::Refused(Reason::UnownedKind(name_hash("zzz"), 90))
        );
        assert_eq!(p.provider_verdicts[0].result(), E_PLAN_KIND);
        // a key twice for the kind of one service: the later provider is refused
        let first = Table {
            provides: &pa,
            kinds: &kind,
            groups: &[grp_of("a", 7, &ks)],
            ..KEEP
        };
        let second = Table {
            provides: &pb,
            groups: &[grp_of("a", 7, &ks)],
            ..KEEP
        };
        let p = run_p(&[], &[Some(bytes(&first)), Some(bytes(&second))]);
        assert_eq!(
            p.provider_verdicts[..2],
            [
                Verdict::Accepted,
                Verdict::Refused(Reason::DuplicateKey(name_hash("a"), 5))
            ]
        );
        // a module with a key of a provider is refused (the providers are judged first)
        let user = Table {
            groups: &[grp_of("a", 7, &ks)],
            ..KEEP
        };
        let p = run_p(&[Some(bytes(&user))], &[Some(bytes(&first))]);
        assert_eq!(p.provider_verdicts[0], Verdict::Accepted);
        assert_eq!(
            p.verdicts[0],
            Verdict::Refused(Reason::DuplicateKey(name_hash("a"), 5))
        );
        // the detail words are the service and the key
        match p.verdicts[0] {
            Verdict::Refused(why) => assert_eq!(why.detail(), [name_hash("a"), 5]),
            Verdict::Accepted => unreachable!(),
        }
    }

    #[test]
    fn a_key_twice_inside_one_module_is_refused() {
        let twice = [0x100u32, 0x100];
        let m = Table {
            groups: &[grp(SERVICE_MACHINE, KIND_MACHINE, &twice)],
            ..KEEP
        };
        let p = run(&[Some(bytes(&m))]);
        let machines = name_hash("machines");
        assert_eq!(
            p.verdicts[0],
            Verdict::Refused(Reason::DuplicateKey(machines, 0x100))
        );
        // two groups of one kind count as one table
        let one = [0x100u32];
        let split = Table {
            groups: &[
                grp(SERVICE_MACHINE, KIND_MACHINE, &one),
                grp(SERVICE_MACHINE, KIND_MACHINE, &one),
            ],
            ..KEEP
        };
        assert_eq!(
            run(&[Some(bytes(&split))]).verdicts[0],
            Verdict::Refused(Reason::DuplicateKey(machines, 0x100))
        );
    }

    #[test]
    fn key_refusal_checks_a_candidate_against_a_live_set() {
        let (a, b) = ([1u32, 2], [3u32]);
        let ta = bytes(&Table {
            groups: &[grp(SERVICE_MACHINE, KIND_MACHINE, &a)],
            ..KEEP
        });
        let tb = bytes(&Table {
            groups: &[grp(SERVICE_EFFECT, KIND_EFFECT, &b)],
            ..KEEP
        });
        let cand = bytes(&Table {
            groups: &[grp(SERVICE_MACHINE, KIND_MACHINE, &[2])],
            ..KEEP
        });
        let (ka, kb, kc) = (
            PackageHeader::parse(&ta).unwrap(),
            PackageHeader::parse(&tb).unwrap(),
            PackageHeader::parse(&cand).unwrap(),
        );
        assert_eq!(key_refusal(&kc, &[Some(&kb), None]), None);
        assert_eq!(
            key_refusal(&kc, &[Some(&kb), Some(&ka)]),
            Some(Reason::DuplicateKey(name_hash("machines"), 2))
        );
    }

    #[test]
    fn the_uses_of_a_provider_count_against_fit_without_a_module_record() {
        let three = Table {
            claims: &[claim(POOL_MACHINE_ROWS, 3)],
            ..KEEP
        };
        let two = Table {
            claims: &[claim(POOL_MACHINE_ROWS, 2)],
            ..KEEP
        };
        let three_p = Table {
            provides: &[Pair { a: 6, b: 0 }],
            ..three
        };
        // 4 machine rows: the provider takes 3, so the module of 2 does not fit
        let p = run_p(&[Some(bytes(&two))], &[Some(bytes(&three_p))]);
        assert_eq!(p.provider_verdicts[0], Verdict::Accepted);
        assert_eq!(
            p.verdicts[0],
            Verdict::Refused(Reason::Fit(CAPK_MACHINE_ROWS))
        );
        // a provider over the capacity is refused
        let five = Table {
            claims: &[claim(POOL_MACHINE_ROWS, 5)],
            provides: &[Pair { a: 7, b: 0 }],
            ..KEEP
        };
        let p = run_p(&[], &[Some(bytes(&five))]);
        assert_eq!(
            p.provider_verdicts[0],
            Verdict::Refused(Reason::Fit(CAPK_MACHINE_ROWS))
        );
        // the providers take no module record: six providers and eight modules fit the eight records
        let provs: Vec<Option<Vec<u8>>> = (0..6u32)
            .map(|k| {
                Some(bytes(&Table {
                    provides: &[Pair { a: 100 + k, b: 0 }],
                    ..KEEP
                }))
            })
            .collect();
        let mods: Vec<Option<Vec<u8>>> = (0..8).map(|_| Some(bytes(&KEEP))).collect();
        let p = run_p(&mods, &provs);
        assert_eq!(p.provider_verdicts[..6], [Verdict::Accepted; 6]);
        assert_eq!(p.verdicts[..8], [Verdict::Accepted; 8]);
    }

    #[test]
    fn the_dsp_load_is_the_largest_machine_for_every_voice_plus_the_effects() {
        let voice = |n| {
            bytes(&Table {
                claims: &[claim(POOL_DSP_COST_VOICE, n)],
                ..KEEP
            })
        };
        let fx = |n| {
            bytes(&Table {
                claims: &[claim(POOL_DSP_COST_FX, n)],
                ..KEEP
            })
        };
        // 4 voices, headroom 1000: machines of 100 and 250 share the voices (250 * 4 = 1000), a third of 60 adds nothing
        let (m1, m2, m3) = (voice(100), voice(250), voice(60));
        let p = run_with(
            &[Some(m1.clone()), Some(m2.clone()), Some(m3.clone())],
            dsp_caps(),
        );
        assert_eq!(p.verdicts[..3], [Verdict::Accepted; 3]);
        assert_eq!(p.dsp_load, (1000, 250));
        // a machine of 251 takes 1004: refused with the DSP load as the reason, and it takes nothing
        let big = voice(251);
        let p = run_with(&[Some(m1.clone()), Some(big.clone())], dsp_caps());
        assert_eq!(
            p.verdicts[..2],
            [
                Verdict::Accepted,
                Verdict::Refused(Reason::Fit(CAPK_DSP_COST))
            ]
        );
        assert_eq!(p.verdicts[1].result(), E_PLAN_FIT);
        assert_eq!(p.dsp_load, (400, 100));
        // effects add up on top of the voices: 800 for the voices, then 100 and 100 fit and one more instruction does not
        let (e1, e2, e3) = (fx(100), fx(100), fx(1));
        let m = voice(200);
        let p = run_with(
            &[
                Some(m.clone()),
                Some(e1.clone()),
                Some(e2.clone()),
                Some(e3.clone()),
            ],
            dsp_caps(),
        );
        assert_eq!(
            p.verdicts[..4],
            [
                Verdict::Accepted,
                Verdict::Accepted,
                Verdict::Accepted,
                Verdict::Refused(Reason::Fit(CAPK_DSP_COST))
            ]
        );
        // a selection of effects only
        let p = run_with(&[Some(fx(1000)), Some(fx(1))], dsp_caps());
        assert_eq!(
            p.verdicts[..2],
            [
                Verdict::Accepted,
                Verdict::Refused(Reason::Fit(CAPK_DSP_COST))
            ]
        );
        // a capacity without the DSP entries (an older runtime) is not judged
        assert_eq!(run(&[Some(voice(u32::MAX))]).verdicts[0], Verdict::Accepted);
    }

    #[test]
    fn the_uses_are_summed_against_the_capacity_the_earlier_modules_left() {
        let three = Table {
            claims: &[claim(POOL_MACHINE_ROWS, 3)],
            ..KEEP
        };
        let two = Table {
            claims: &[claim(POOL_MACHINE_ROWS, 2)],
            ..KEEP
        };
        let one = Table {
            claims: &[claim(POOL_MACHINE_ROWS, 1)],
            ..KEEP
        };
        // 4 machine rows: 3 fit, 2 more do not, 1 more does; a refused module takes nothing
        let p = run(&[Some(bytes(&three)), Some(bytes(&two)), Some(bytes(&one))]);
        assert_eq!(
            p.verdicts[..3],
            [
                Verdict::Accepted,
                Verdict::Refused(Reason::Fit(CAPK_MACHINE_ROWS)),
                Verdict::Accepted
            ]
        );
        assert_eq!(p.verdicts[1].result(), E_PLAN_FIT);
    }

    #[test]
    fn a_full_selection_of_modules_that_use_nothing_is_accepted() {
        // eight modules, eight selection paths and eight module records: the plan counts the paths as it takes the modules, so all fit
        let tables: Vec<Option<Vec<u8>>> = (0..8).map(|_| Some(bytes(&KEEP))).collect();
        let p = run(&tables);
        assert_eq!(p.verdicts[..8], [Verdict::Accepted; 8]);
    }
}
