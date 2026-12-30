use super::*;
use dkheader::{aggregate, limit_kind, name_hash, write_table, Claim, Pair, Resource, Slot, Table};
use dkrt_fit::ledger::{FitError, ResourceLedger};
use dkrt_fit::VoiceTerms;
use std::vec;
use std::vec::Vec;

const DEVICE: u32 = 2;
const ARENA: u32 = 4096;
const HEADROOM: u32 = 1000;

fn bytes(t: &Table) -> Vec<u8> {
    let mut b = vec![0u8; dkheader::table_size(t)];
    write_table(t, &mut b).unwrap();
    b
}

fn id(n: u8) -> PackageId {
    PackageId(n)
}

fn service(name: &str) -> [Pair; 1] {
    [Pair {
        a: name_hash(name),
        b: 0x000f00,
    }]
}

fn pool(name: &str, limit: u32) -> Resource {
    Resource {
        name: name_hash(name),
        limit,
        limit_src: limit_src::NUMBER,
        limit_kind: limit_kind::BUDGET,
        scale_src: scale_src::NONE,
        ..Resource::default()
    }
}

fn claim(owner: &str, name: &str, count: u32) -> Claim {
    Claim {
        owner: name_hash(owner),
        resource: name_hash(name),
        count,
    }
}

fn sheet(tables: &[(PackageId, Vec<u8>)]) -> std::boxed::Box<PoolSheet> {
    let views: Vec<(PackageId, &[u8])> = tables.iter().map(|(i, b)| (*i, b.as_slice())).collect();
    PoolSheet::read(&views, DEVICE, ARENA, HEADROOM, &NoTables)
}

#[test]
fn a_service_pool_is_declared_with_its_packed_limit_and_a_claim_on_it_becomes_a_want() {
    let pools = [pool("slots", 4)];
    let svc = bytes(&Table {
        provides: &service("fx"),
        resources: &pools,
        ..Table::default()
    });
    let claims = [claim("fx", "slots", 3)];
    let user = bytes(&Table {
        claims: &claims,
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc), (id(0), user)]);
    let own = s.resources(id(8));
    assert_eq!(
        (own.len(), own[0].name(), own[0].limit()),
        (1, name_hash("slots"), 4)
    );
    // the want names the pool by its owner, the package that provides `fx`
    let want = s.wants(id(0));
    assert_eq!(want.len(), 1);
    let mut l = ResourceLedger::new();
    l.declare(Owner::Package(OwnerId(8)), &own[0]).unwrap();
    assert_eq!(l.fits(want), Ok(()));
    l.claim(OwnerId(0), want).unwrap();
    assert!(l.fits(want).is_err(), "3 of 4 are claimed");
}

#[test]
fn a_profile_limit_is_the_value_of_the_key_in_the_profile_of_the_device() {
    let mut p = pool("slots", 0);
    p.limit_src = limit_src::PROFILE;
    p.limit = name_hash("fx_slots");
    let svc = bytes(&Table {
        provides: &service("fx"),
        resources: &[p],
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc)]);
    let want = dkrt_abi::profiles::limits(DEVICE)
        .iter()
        .find(|&&(k, _)| k == name_hash("fx_slots"))
        .map(|&(_, v)| v)
        .expect("the profile has fx_slots");
    assert!(want > 0, "the device has effect slots");
    assert_eq!(s.resources(id(8))[0].limit(), want);
}

#[test]
fn a_pool_whose_limit_is_not_read_yet_is_declared_with_none_and_refuses_every_claim() {
    let pool_with = |src: u8, limit: u32| {
        let mut p = pool("slots", 0);
        p.limit_src = src;
        p.limit = limit;
        let svc = bytes(&Table {
            provides: &service("fx"),
            resources: &[p],
            ..Table::default()
        });
        sheet(&[(id(8), svc)]).resources(id(8))[0].limit()
    };
    // a key the device lacks, a platform table the image does not bind, and `init`
    assert_eq!(pool_with(limit_src::PROFILE, name_hash("no_such_key")), 0);
    assert_eq!(pool_with(limit_src::TABLE, name_hash("machine_types")), 0);
    assert_eq!(pool_with(limit_src::INIT, 0), 0);
}

#[test]
fn a_table_limit_is_the_capacity_of_the_bound_table_of_that_name() {
    let mut p = pool("param_rows", 0);
    p.limit_src = limit_src::TABLE;
    p.limit = name_hash("machine_param_rows");
    let svc = bytes(&Table {
        provides: &service("machines"),
        resources: &[p],
        ..Table::default()
    });
    let views = [(id(8), svc.as_slice())];
    let bound = |name: u32| (name == name_hash("machine_param_rows")).then_some(32);
    let s = PoolSheet::read(&views, DEVICE, ARENA, HEADROOM, &bound);
    assert_eq!(s.resources(id(8))[0].limit(), 32);
    assert!(!s.is_unknown(id(8)));
    // a table of another name is not this pool's: the image does not know the limit
    let other = |name: u32| (name == name_hash("fx_param_rows")).then_some(32);
    let s = PoolSheet::read(&views, DEVICE, ARENA, HEADROOM, &other);
    assert!(s.is_unknown(id(8)));
}

#[test]
fn a_max_pool_scales_by_a_profile_key_and_draws_from_the_core_dsp_cost() {
    let mut voice = pool("voice_cost", u32::MAX);
    voice.aggregate = aggregate::MAX;
    voice.scale_src = scale_src::PROFILE;
    voice.scale = name_hash("dsp_voices");
    voice.draws_owner = name_hash("core");
    voice.draws_name = name_hash("dsp_cost");
    let svc = bytes(&Table {
        provides: &service("machines"),
        resources: &[voice],
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc)]);
    let mut l = ResourceLedger::new();
    l.declare(Owner::Core, &s.core()[1]).unwrap();
    l.declare(Owner::Package(OwnerId(8)), &s.resources(id(8))[0])
        .unwrap();
    let voices = dkrt_abi::profiles::limits(DEVICE)
        .iter()
        .find(|&&(k, _)| k == name_hash("dsp_voices"))
        .map(|&(_, v)| v)
        .unwrap();
    assert!(voices > 1);
    // one voice at the ceiling fits, one instruction more does not: the largest claim counts for every voice, with the device's voice terms
    let top = VoiceTerms::of_profile(dkrt_abi::profiles::limits(DEVICE)).ceiling(voices, HEADROOM);
    let cost = PoolKey::new(Owner::Package(OwnerId(8)), name_hash("voice_cost"));
    assert_eq!(l.fits(&[Want::new(cost, top)]), Ok(()));
    assert!(l.fits(&[Want::new(cost, top + 1)]).is_err());
}

#[test]
fn a_claim_on_a_pool_no_service_declares_never_fits_and_names_it() {
    let claims = [
        claim("machines", "types", 2),
        claim("core", "nothing", 1),
        claim("nobody", "x", 1),
    ];
    let t = bytes(&Table {
        claims: &claims,
        ..Table::default()
    });
    let s = sheet(&[(id(0), t)]);
    let absent =
        |owner: &str, name: &str| PoolKey::new(Owner::absent(name_hash(owner)), name_hash(name));
    // an unknown name of the core is not a pool claim (the record block is such a one)
    let wants: Vec<_> = s.wants(id(0)).iter().map(|w| w.pool()).collect();
    assert_eq!(wants, [absent("machines", "types"), absent("nobody", "x")]);
    let short = ResourceLedger::new().fits(s.wants(id(0))).unwrap_err();
    assert_eq!(
        (short.pool(), short.free(), short.holder()),
        (absent("machines", "types"), 0, None)
    );
}

#[test]
fn the_record_block_is_a_claim_on_the_core_arena_in_arena_blocks() {
    let claims = [claim("core", "arena", 100)];
    let t = bytes(&Table {
        claims: &claims,
        ..Table::default()
    });
    let s = sheet(&[(id(0), t)]);
    assert_eq!(s.core()[0].name(), POOL_ARENA);
    assert_eq!(
        (s.core()[0].limit(), s.core()[1].limit()),
        (ARENA, HEADROOM)
    );
    let want = s.wants(id(0));
    assert_eq!(want.len(), 1);
    let mut l = ResourceLedger::new();
    l.declare(Owner::Core, &s.core()[0]).unwrap();
    // 100 bytes are one block of 112 and a header of 16; the arena of 4096 holds 31 of them
    let block = dkheader::arena_block(100).unwrap();
    assert_eq!(block, 128);
    for n in 0..(ARENA / block) as u8 {
        l.claim(OwnerId(n), want).unwrap();
    }
    assert!(l.claim(OwnerId(31), want).is_err());
}

#[test]
fn a_hook_site_and_a_slot_are_claims_on_platform_pools_of_one_and_two_hooks_of_a_name_are_one() {
    let hooks = [
        Pair { a: 0x1111, b: 0x40 },
        Pair { a: 0x2222, b: 0x44 },
        Pair { a: 0x1111, b: 0x48 },
    ];
    let slots = [Slot {
        id: 0x3333,
        flags: 0,
        entry: 0,
    }];
    let claims = [claim("core", "arena", 16)];
    let svc = bytes(&Table {
        provides: &service("fx"),
        hooks: &hooks,
        slots: &slots,
        claims: &claims,
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc)]);
    let names: Vec<u32> = s
        .platform_claims(id(8))
        .iter()
        .map(|w| w.pool().name())
        .collect();
    assert_eq!(
        names,
        [site_pool(0x1111), site_pool(0x2222), slot_pool(0x3333)]
    );
    assert!(s.platform_claims(id(8)).iter().all(|w| w.units() == 1));
    assert!(s
        .platform_claims(id(8))
        .iter()
        .all(|w| w.pool().owner() == Owner::Core));
    // the claims on platform pools are the first of the wants, then the claims of the file
    assert_eq!(s.wants(id(8)).len(), 4);
    assert_eq!(&s.wants(id(8))[..3], s.platform_claims(id(8)));
    assert!(s.resources(id(8)).is_empty());
    // a site and a slot of one hash are two pools
    assert_ne!(site_pool(7), slot_pool(7));
}

#[test]
fn rows_of_a_shared_table_are_platform_claims_of_that_many_units_before_the_files_claims() {
    let hook = [Pair { a: 0x1111, b: 0x40 }];
    let claims = [
        claim("core", "arena", 16),
        Claim {
            owner: dkheader::TABLE_ROWS_OWNER,
            resource: name_hash("keys"),
            count: 3,
        },
    ];
    let svc = bytes(&Table {
        provides: &service("fx"),
        hooks: &hook,
        claims: &claims,
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc)]);
    let table = PoolKey::new(Owner::Core, table_pool(name_hash("keys")));
    let platform = s.platform_claims(id(8));
    assert_eq!(
        platform
            .iter()
            .map(|w| (w.pool(), w.units()))
            .collect::<Vec<_>>(),
        [
            (PoolKey::new(Owner::Core, site_pool(0x1111)), 1),
            (table, 3)
        ]
    );
    // the claim on the arena is the want after them; the table claim is not a want twice
    assert_eq!(s.wants(id(8)).len(), 3);
    // the ledger holds the rows of the table: three of a table of four leave one, a second service's two are short
    let decl = ResourceDecl::new(table_pool(name_hash("keys")), 4, Aggregate::Sum);
    let other = [Want::new(table, 2)];
    let l = ResourceLedger::new();
    let pending = [(Owner::Core, &decl)];
    let rows = &platform[1..];
    assert_eq!(l.fits_with(&pending, &[], &[(OwnerId(8), rows)]), Ok(()));
    assert!(matches!(
        l.fits_with(&pending, &[], &[(OwnerId(8), rows), (OwnerId(9), &other)]),
        Err(FitError::Short(_))
    ));
}

#[test]
fn the_hooks_and_slots_of_another_device_are_not_this_devices() {
    // the top byte of a hook entry and bits 16 to 23 of a slot's flags are the device mask: bit `id - 1`
    let other = 1u32 << (DEVICE % 8);
    let hooks = [Pair {
        a: 0x1111,
        b: 0x40 | other << 24,
    }];
    let slots = [Slot {
        id: 0x3333,
        flags: other << 16,
        entry: 0,
    }];
    let svc = bytes(&Table {
        provides: &service("fx"),
        hooks: &hooks,
        slots: &slots,
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc)]);
    assert!(s.platform_claims(id(8)).is_empty() && s.wants(id(8)).is_empty());
}

#[test]
fn a_site_two_services_take_is_short_for_the_second_and_the_short_names_the_first() {
    let hooks = [Pair { a: 0x1111, b: 0x40 }];
    let a = bytes(&Table {
        provides: &service("a"),
        hooks: &hooks,
        ..Table::default()
    });
    let b = bytes(&Table {
        provides: &service("b"),
        hooks: &hooks,
        ..Table::default()
    });
    let s = sheet(&[(id(8), a), (id(9), b)]);
    // both claim the site: the ledger declares it once (when the first is planned), a pool of one
    let site = site_pool(0x1111);
    let decl = ResourceDecl::new(site, 1, Aggregate::Sum);
    let (wa, wb) = (s.wants(id(8)), s.wants(id(9)));
    assert_eq!(wa[0].pool(), PoolKey::new(Owner::Core, site));
    assert_eq!(wb[0].pool(), PoolKey::new(Owner::Core, site));
    let l = ResourceLedger::new();
    let pending = [(Owner::Core, &decl)];
    assert_eq!(
        l.fits_with(&pending, &[], &[(OwnerId(8), wa)]),
        Ok(()),
        "the first holds the site"
    );
    let Err(FitError::Short(short)) =
        l.fits_with(&pending, &[], &[(OwnerId(8), wa), (OwnerId(9), wb)])
    else {
        panic!("a second claim of a site of one is short")
    };
    assert_eq!(short.pool(), PoolKey::new(Owner::Core, site));
    assert_eq!((short.need(), short.free()), (1, 0));
    assert_eq!(short.holder(), Some(OwnerId(8)));
}

#[test]
fn a_package_with_more_items_than_the_sheet_holds_is_marked_full() {
    let hooks: Vec<Pair> = (0..MAX_CLAIMS as u32 + 4)
        .map(|n| Pair {
            a: 0x100 + n,
            b: 0x40,
        })
        .collect();
    let svc = bytes(&Table {
        provides: &service("big"),
        hooks: &hooks,
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc), (id(0), bytes(&Table::default()))]);
    assert!(s.is_full(id(8)));
    assert!(!s.is_full(id(0)));
    // too many pools for the services' places is full too
    let pools: Vec<Resource> = (0..OWN_MAX + 1)
        .map(|n| pool(&std::format!("p{n}"), 1))
        .collect();
    let many = bytes(&Table {
        provides: &service("many"),
        resources: &pools,
        ..Table::default()
    });
    assert!(sheet(&[(id(9), many)]).is_full(id(9)));
}

#[test]
fn a_pool_that_draws_from_another_and_the_aggregate_are_read_from_the_item() {
    let mut cost = pool("cost", u32::MAX);
    cost.aggregate = aggregate::MAX;
    cost.scale_src = scale_src::NUMBER;
    cost.scale = 4;
    cost.draws_owner = POOL_OWNER_CORE;
    cost.draws_name = POOL_DSP_COST;
    let svc = bytes(&Table {
        provides: &service("machines"),
        resources: &[cost],
        ..Table::default()
    });
    let top = VoiceTerms::of_profile(dkrt_abi::profiles::limits(DEVICE)).ceiling(4, HEADROOM);
    let claims = [claim("machines", "cost", top)];
    let user = bytes(&Table {
        claims: &claims,
        ..Table::default()
    });
    let s = sheet(&[(id(8), svc), (id(0), user)]);
    let mut l = ResourceLedger::new();
    l.declare(Owner::Core, &s.core()[1]).unwrap();
    l.declare(Owner::Package(OwnerId(8)), &s.resources(id(8))[0])
        .unwrap();
    // the largest claim counts for the 4 units, with the device's voice terms, against the headroom of 1000: the ceiling fits, one more does not
    assert_eq!(l.fits(s.wants(id(0))), Ok(()));
    let over = [Want::new(
        PoolKey::new(Owner::Package(OwnerId(8)), name_hash("cost")),
        top + 1,
    )];
    assert!(l.fits(&over).is_err());
}

const POOL_OWNER_CORE: u32 = CORE;

/// A voices' pool (a `Max` pool that draws from the DSP load) takes the device's voice terms from its profile: the Digitone II credits a replaced voice.
#[test]
fn a_pool_that_draws_from_the_dsp_load_carries_the_voice_terms_of_the_device() {
    let mut cost = pool("voice_cost", u32::MAX);
    cost.aggregate = aggregate::MAX;
    cost.scale_src = scale_src::NUMBER;
    cost.scale = 16;
    cost.draws_owner = POOL_OWNER_CORE;
    cost.draws_name = POOL_DSP_COST;
    let mut other = cost.clone();
    other.name = name_hash("other");
    other.draws_name = POOL_ARENA;
    let svc = bytes(&Table {
        provides: &service("machines"),
        resources: &[cost, other],
        ..Table::default()
    });
    for device in [dkrt_abi::profiles::DN2, dkrt_abi::profiles::DT2] {
        let views = [(id(8), svc.as_slice())];
        let s = PoolSheet::read(&views, device.id, ARENA, HEADROOM, &NoTables);
        let terms = VoiceTerms::of_profile(dkrt_abi::profiles::limits(device.id));
        assert_ne!(terms, VoiceTerms::NONE, "{}", device.id);
        let of = |i: usize, voice| {
            let mut l = ResourceLedger::new();
            for d in s.core() {
                l.declare(Owner::Core, d).unwrap();
            }
            l.declare(Owner::Package(OwnerId(8)), &s.resources(id(8))[i])
                .unwrap();
            let at = (0..dkrt_fit::ledger::MAX_POOLS)
                .filter_map(|n| l.shape_at(n))
                .find(|shape| shape.0 != 0)
                .unwrap();
            assert_eq!(at.1, voice, "{}: pool {i}", device.id);
        };
        of(0, terms);
        of(1, VoiceTerms::NONE);
    }
}

/// A number the image does not know is told from a 0 it states: only the first refuses the service.
#[test]
fn a_limit_the_image_does_not_know_is_not_a_zero() {
    // the Digitakt II has no page rows: its profile says `page_rows = 0` and its image has no such table
    let dt2 = 1;
    let zero_key = name_hash("page_rows");
    let of = |src: u8, key: u32| {
        let mut p = pool("a", key);
        p.limit_src = src;
        let svc = bytes(&Table {
            provides: &service("machines"),
            resources: &[p],
            ..Table::default()
        });
        let views = [(id(8), svc.as_slice())];
        let s = PoolSheet::read(&views, dt2, ARENA, HEADROOM, &NoTables);
        (s.resources(id(8))[0].limit(), s.is_unknown(id(8)))
    };
    // a real 0: written, the profile's, and a table of no rows that the profile says is 0
    assert_eq!(of(limit_src::NUMBER, 0), (0, false));
    assert_eq!(of(limit_src::PROFILE, zero_key), (0, false));
    assert_eq!(of(limit_src::TABLE, zero_key), (0, false));
    // no such key, no such table
    let unknown = name_hash("no_such_number");
    assert_eq!(of(limit_src::PROFILE, unknown), (0, true));
    assert_eq!(of(limit_src::TABLE, unknown), (0, true));
    // a table the profile says has rows, which the image does not bind
    assert_eq!(of(limit_src::TABLE, name_hash("dsp_voices")), (0, true));
    // a scale is read the same way
    let mut p = pool("a", 1);
    p.aggregate = aggregate::MAX;
    p.scale_src = scale_src::PROFILE;
    p.scale = unknown;
    let svc = bytes(&Table {
        provides: &service("machines"),
        resources: &[p],
        ..Table::default()
    });
    let views = [(id(8), svc.as_slice())];
    assert!(PoolSheet::read(&views, dt2, ARENA, HEADROOM, &NoTables).is_unknown(id(8)));
}
