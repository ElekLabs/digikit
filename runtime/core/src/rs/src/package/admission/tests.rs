use super::*;
use crate::package::fixture_provider::{table, Nothing};
use dkheader::{name_hash, write_table, Group, KindDecl, Pair, Table};
use dkheader::{KIND_EFFECT, KIND_MACHINE, SERVICE_EFFECT, SERVICE_MACHINE};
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

/// What the admission said, by selection index and provider index.
struct Plan {
    verdicts: [Verdict; BOOT_ROWS],
    provider_verdicts: [Verdict; PROVIDER_MAX],
}

/// The providers in index order, then the modules in index order: the order of a bring-up of a graph with no needs.
fn admit(mods: &[Option<Vec<u8>>], provs: &[Option<Vec<u8>>]) -> Plan {
    let services = services();
    fn parse(t: &[Option<Vec<u8>>]) -> Vec<Option<PackageHeader<'_>>> {
        t.iter()
            .map(|t| t.as_ref().map(|b| PackageHeader::parse(b).unwrap()))
            .collect()
    }
    let (mods, provs) = (parse(mods), parse(provs));
    let mut a = Admission::new();
    let mut p = Plan {
        verdicts: [Verdict::Accepted; BOOT_ROWS],
        provider_verdicts: [Verdict::Accepted; PROVIDER_MAX],
    };
    for j in 0..provs.len() {
        p.provider_verdicts[j] = a.judge_provider(&services, &provs, j);
    }
    for j in 0..mods.len() {
        p.verdicts[j] = a.judge_module(&services, &mods, &provs, j);
    }
    p
}

fn run(tables: &[Option<Vec<u8>>]) -> Plan {
    admit(tables, &[])
}

fn run_p(mods: &[Option<Vec<u8>>], provs: &[Option<Vec<u8>>]) -> Plan {
    admit(mods, provs)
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
    tails: &[],
    callback_order: None,
    service_imports: &[],
    payloads: &[],
    labels: &[],
    actions: &[],
    key_bindings: &[],
    identity: None,
};

#[test]
fn a_module_with_no_table_is_accepted_and_takes_nothing() {
    let p = run(&[None, Some(bytes(&KEEP)), None]);
    assert_eq!(p.verdicts[..3], [Verdict::Accepted; 3]);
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
fn a_provider_that_is_there_is_not_judged_again() {
    // a provider of a service the service table has a row for: a boot's judgment refuses it, a live admission keeps it
    let provider = bytes(&Table {
        provides: &[Pair {
            a: name_hash("machines"),
            b: 0,
        }],
        ..KEEP
    });
    let two = bytes(&KEEP);
    let services = services();
    let (p, m) = (
        [Some(PackageHeader::parse(&provider).unwrap())],
        [Some(PackageHeader::parse(&two).unwrap())],
    );
    let mut boot = Admission::new();
    assert_eq!(
        boot.judge_provider(&services, &p, 0),
        Verdict::Refused(Reason::Short(
            name_hash("machines"),
            dkrt_abi::plan::POOL_SERVICES
        ))
    );
    let mut live = Admission::new();
    live.provider_is_there(0);
    assert_eq!(
        live.judge_module(&services, &m, &p, 0),
        Verdict::Accepted,
        "a provider that is there is not judged again"
    );
}

#[test]
fn keys_for_a_kind_nobody_owns_are_refused_and_a_provider_of_the_service_makes_the_kind_owned() {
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
fn a_full_selection_of_modules_that_use_nothing_is_accepted() {
    // eight modules, eight selection paths and eight module records: the plan counts the paths as it takes the modules, so all fit
    let tables: Vec<Option<Vec<u8>>> = (0..8).map(|_| Some(bytes(&KEEP))).collect();
    let p = run(&tables);
    assert_eq!(p.verdicts[..8], [Verdict::Accepted; 8]);
}
