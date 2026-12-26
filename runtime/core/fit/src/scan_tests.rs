extern crate std;

use super::*;
use dkrt_sdk::SCAN_NEED_UNMET;
use std::vec::Vec;

fn text(b: &[u8]) -> &str {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..n]).unwrap()
}

fn pool(i: usize, limit: u32) -> Pool {
    Pool {
        row: DkrtPool {
            owner: CORE,
            name: core(i),
            limit,
            used: 0,
            largest: limit,
            limit_kind: 0,
            label: [0; 4],
        },
        shape: Shape::default(),
    }
}

fn caps() -> Vec<Pool> {
    std::vec![
        pool(CORE_POOL_MODULES, 8),
        pool(CORE_POOL_SELECTION, 8),
        pool(CORE_POOL_ARENA, 524288),
        pool(CORE_POOL_DSP_AREA, 1_000_000)
    ]
}

fn entry(flags: u32, arena: u32, dsp: u32) -> DkrtScan {
    // SAFETY: plain integers
    let mut e: DkrtScan = unsafe { core::mem::zeroed() };
    e.flags = flags;
    e.need_arena = arena;
    e.need_dsp_area = dsp;
    e
}

fn out() -> std::boxed::Box<DkrtFitOut> {
    // SAFETY: plain integers
    std::boxed::Box::new(unsafe { core::mem::zeroed() })
}

#[test]
fn sizes_read_as_the_menu_shows_them() {
    for (n, want) in [
        (0, "<1K"),
        (1023, "<1K"),
        (1024, "1K"),
        (265_000, "259K"),
        (1_300_000, "1.2M"),
    ] {
        let mut b = [0u8; 8];
        size_k(&mut b, n);
        assert_eq!(text(&b), want, "{n}");
    }
}

#[test]
fn a_ticked_set_is_taken_first_and_the_rest_is_judged_against_it() {
    let both = SCAN_COMPAT | SCAN_NEEDS;
    // two modules of 600 KB DSP each: either fits alone, not both
    let e = [
        entry(both, 1024, 600_000),
        entry(both, 1024, 600_000),
        entry(SCAN_COMPAT, 0, 0),
        entry(SCAN_NEEDS, 0, 0),
    ];
    let mut o = out();
    assert_eq!(
        fit_set(&mut caps(), &e, &[0, 0, 0, 0], &mut o),
        [None, None]
    );
    assert_eq!(o.count, 4);
    assert_eq!((o.rows[0].wont, o.rows[1].wont), (0, 0));
    assert_eq!(text(&o.line), "");
    assert_eq!(text(&o.rows[0].mem), "587K");
    let load = fit_set(&mut caps(), &e, &[1, 0, 0, 0], &mut o);
    assert_eq!(load, [Some(60), Some(1)]);
    assert_eq!((o.rows[0].wont, o.rows[1].wont), (0, 1));
    assert_eq!(text(&o.rows[1].reason), "DSP 586K > 390K FREE");
    assert_eq!(text(&o.rows[1].brief), "DSP 586K>390K");
    assert_eq!(text(&o.line), "DSP 60% CPU 1%");
    // a ticked one that does not fit is flagged and not taken
    fit_set(&mut caps(), &e, &[1, 1, 0, 0], &mut o);
    assert_eq!((o.rows[0].wont, o.rows[1].wont), (0, 1));
    // no verdict without needs or without a compatible header
    assert_eq!((o.rows[2].wont, o.rows[3].wont), (0, 0));
    assert_eq!(text(&o.rows[2].mem), "");
}

/// The needs an entry carries, memory and claims, are the ones the menu's scan wrote; a claim past `SCAN_CLAIMS` is not read.
#[test]
fn an_entry_carries_the_memory_and_the_claims_of_its_needs() {
    let mut n = Needs::default();
    n.file_size = 77;
    n.arena = 5;
    n.arena_xfer = 6;
    n.dsp_area = 7;
    n.dsp_align = 8;
    n.claim(1, 2, 3).unwrap();
    n.claim(4, 5, 6).unwrap();
    let mut e = entry(0, 0, 0);
    set_scan_needs(&mut e, &n);
    assert_eq!(e.flags & SCAN_NEEDS, SCAN_NEEDS);
    assert_eq!(scan_needs(&e), n);
    e.claims_n = 99;
    assert_eq!(
        scan_needs(&e).claims().len(),
        2,
        "the count is bounded by the entry"
    );
}

/// The menu's claim on a module of a pool judges against the ledger's figures like a host does, and a ticked module that takes the last row refuses the next.
#[test]
fn a_claim_of_a_ticked_module_is_taken_before_the_others_are_judged() {
    let mut p = caps();
    let owner = dkheader::name_hash("machines");
    let types = dkheader::name_hash("types");
    p.push(Pool {
        row: DkrtPool {
            owner,
            name: types,
            limit: 1,
            used: 0,
            largest: 1,
            limit_kind: 0,
            label: *b"MACH",
        },
        shape: Shape::default(),
    });
    let mut a = entry(SCAN_COMPAT | SCAN_NEEDS, 0, 0);
    let mut n = Needs::default();
    n.claim(owner, types, 1).unwrap();
    set_scan_needs(&mut a, &n);
    let e = [a, a];
    let mut o = out();
    fit_set(&mut p, &e, &[1, 0], &mut o);
    assert_eq!((o.rows[0].wont, o.rows[1].wont), (0, 1));
    assert_eq!(
        (o.rows[1].short_owner, o.rows[1].short_name),
        (owner, types)
    );
    assert_eq!(text(&o.rows[1].reason), "MACH 1 > 0 FREE");
}

#[test]
fn a_listing_fills_the_needs_and_the_identity_of_an_entry() {
    use dkheader::{category, module_type, Identity};
    let mut needs = Needs::default();
    needs.arena = 4096;
    let identity = Identity::new(module_type::LFO_SHAPE, category::LFO, "tom").unwrap();
    let mut e = entry(0, 0, 0);
    set_scan_listing(
        &mut e,
        &Listing {
            needs,
            identity,
            name: dkheader::DisplayName::new("LFO Shapes 1").unwrap(),
            version: 0x0001_0203,
            hard_needs: Default::default(),
        },
    );
    assert_eq!(e.flags & SCAN_NEEDS, SCAN_NEEDS);
    assert_eq!(e.need_arena, 4096);
    assert_eq!(
        (e.version, e.kind, e.category, text(&e.author)),
        (0x0001_0203, module_type::LFO_SHAPE, category::LFO, "tom")
    );
    assert_eq!(text(&e.name), "LFO Shapes 1");
}

/// A module file of `runtime` with a table that names it, and a DSP section of `dsp_device` when one is given.
fn card_file(runtime: u32, dsp_device: Option<u32>) -> [u8; 512] {
    use dkheader::{write_table, DisplayName, Identity, Table};
    let mut f = [0u8; 512];
    let mut put =
        |at: u32, v: u32| f[at as usize..at as usize + 4].copy_from_slice(&v.to_be_bytes());
    let table = 0x100;
    for (at, v) in [
        (dkheader::H_MAGIC, dkheader::MAGIC),
        (dkheader::H_RUNTIME, runtime),
    ] {
        put(at, v);
    }
    if let Some(device) = dsp_device {
        put(dkheader::H_DSP_OFF, 0x180);
        put(dkheader::H_DSP_SIZE, 0x40);
        put(0x180 + dkheader::DSP_H_DEVICE, device);
    }
    let t = Table {
        identity: Identity::new(dkheader::module_type::FX, dkheader::category::FX, "digikit"),
        display_name: DisplayName::new("Ascend"),
        ..Table::default()
    };
    write_table(&t, &mut f[table..table + 0x80]).unwrap();
    f
}

/// The listing of a file is the same whether it loads or not (`listing_of` reads it, tested in dkheader); this fills an entry with one of these facts.
fn scanned(f: &[u8], device: u32) -> (Option<Refusal>, DkrtScan) {
    let word = |at: u32| {
        f.get(at as usize..at as usize + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
    };
    let refusal = Refusal::of(word, device, |needs| needs == 0x0000_1501);
    let mut needs = Needs::default();
    needs.arena = 4096;
    let listing = Listing {
        needs,
        identity: dkheader::Identity::new(
            dkheader::module_type::FX,
            dkheader::category::FX,
            "digikit",
        )
        .unwrap(),
        name: dkheader::DisplayName::new("Ascend").unwrap(),
        version: 1,
        hard_needs: Default::default(),
    };
    let mut e = entry(0, 0, 0);
    e.flags = 0;
    set_scan_file(&mut e, refusal, Some(&listing), |_| true);
    (refusal, e)
}

#[test]
fn a_file_of_an_older_runtime_or_another_device_is_not_compatible_and_still_says_what_it_is() {
    for (f, expected) in [
        (card_file(0x0000_1300, None), Refusal::Runtime(0x0000_1300)),
        (card_file(0x0000_1501, Some(2)), Refusal::Device),
    ] {
        let (refusal, e) = scanned(&f, 1);
        assert_eq!(refusal, Some(expected));
        // no SCAN_COMPAT, and never hidden for a need that nothing meets
        assert_eq!(e.flags & (SCAN_COMPAT | SCAN_NEED_UNMET), 0);
        assert_eq!(e.flags & SCAN_NEEDS, SCAN_NEEDS);
        assert_eq!(e.category, dkheader::category::FX);
        assert_eq!(text(&e.name), "Ascend");
    }
}

#[test]
fn a_file_that_loads_is_compatible_and_takes_the_verdict_of_its_needs() {
    let (refusal, e) = scanned(&card_file(0x0000_1501, Some(1)), 1);
    assert_eq!(refusal, None);
    assert_eq!(
        e.flags & (SCAN_COMPAT | SCAN_NEED_UNMET),
        SCAN_COMPAT | SCAN_NEED_UNMET
    );
}

#[test]
fn a_file_that_is_not_compatible_resets_no_pool() {
    // a claimed pool that something holds in full
    let mut full = pool(CORE_POOL_MODULES, 3);
    (
        full.row.owner,
        full.row.name,
        full.row.used,
        full.row.largest,
    ) = (7, 1, 3, 0);
    let mut pools = caps();
    pools.push(full);
    let claiming = |flags| {
        let mut e = entry(flags, 0, 0);
        e.claims_n = 1;
        (e.claims[0].owner, e.claims[0].name, e.claims[0].units) = (7, 1, 1);
        e
    };
    let e = [claiming(SCAN_NEEDS), entry(SCAN_COMPAT | SCAN_NEEDS, 0, 0)];
    let mut o = out();
    fit_set(&mut pools, &e, &[0, 0], &mut o);
    assert_eq!(pools.last().unwrap().row.used, 3);
}
