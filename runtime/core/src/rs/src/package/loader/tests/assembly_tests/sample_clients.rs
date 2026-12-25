//! The pool `samples.clients` over the real packed outputs: a module with a track table claims one client in its header, a load that does not fit is refused by the pool's name before anything is
//! placed, and a module that only opens a pool (`track-select`) claims none where a DSP plays the samples, so it loads with every client taken.
use super::*;
use crate::package::refusal_detail::RULE_POOL_SHORT;
use dkrt_abi::plan::POOL_ARENA;
use dkrt_fit::ledger::{Owner, PoolKey, PoolReport, MAX_POOLS};

type Runtime = crate::package::lifecycle::Rt<FakePlatform, Card, DeviceRegistry>;

const SAMPLE_TABLE: Fixture = Fixture {
    leaf: "sample-table",
    nx: "test/sample-table",
};

fn pools(rt: &mut Runtime) -> Vec<PoolReport> {
    let mut rows = [PoolReport::EMPTY; MAX_POOLS];
    let n = rt.manager().unwrap().ledger().report(&mut rows);
    rows[..n].to_vec()
}

fn claim_in_header(dev: Dev, m: &Fixture) -> u32 {
    let table = table_of(&packed(dev, m.leaf, "dkm", m.nx));
    PackageHeader::parse(&table)
        .unwrap()
        .claim_of(name_hash("samples"), name_hash("clients"))
}

/// Takes every client that is left, as the service does at run time.
fn take_every_client(rt: &mut Runtime) {
    let pool = pools(rt)
        .into_iter()
        .find(|r| r.pool().name() == name_hash("clients"))
        .expect("the samples service declares its pool");
    rt.manager()
        .unwrap()
        .claim_service_units(
            name_hash("samples"),
            name_hash("clients"),
            pool.limit() - pool.used(),
        )
        .expect("the samples service is up")
        .expect("what is left fits");
}

#[test]
fn a_sample_machine_that_does_not_fit_is_refused_by_the_pool_and_leaves_nothing() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        assert_eq!(claim_in_header(dev, &SAMPLE_TABLE), 1, "{}", dev.name);
        let image = Image::read(dev, "emulator");
        unsafe {
            // `track-select` is up and has brought the samples service; the module with a track table is loaded live
            let (mut l, plan) = planned(dev, &image, &[&TRACK_SELECT, &SAMPLE_TABLE], &SERVICES);
            let _dsp = dsp_env(dev, &l, &plan);
            let rec = boot_record(&[TRACK_SELECT.leaf]);
            let mut rt = Box::new(Runtime::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            assert_eq!(rt.refusal(0), None, "{}", dev.name);
            take_every_client(&mut rt);
            let before = pools(&mut rt);
            assert!(before
                .iter()
                .any(|r| r.pool() == PoolKey::new(Owner::Core, POOL_ARENA)));
            let writes = l.p.calls.borrow().len();

            let path = std::format!("modules/{}.dkm\0", SAMPLE_TABLE.leaf).into_bytes();
            // the live job's order: the check before anything is taken, then the load
            assert_eq!(
                rt.live_check_load(1, path.as_ptr()),
                E_PLAN_FIT,
                "{}",
                dev.name
            );
            let detail = l.take_refusal();
            assert_eq!(
                (detail.rule(), detail.arg()),
                (RULE_POOL_SHORT, name_hash("clients") & 0xffff),
                "{}: the pool is named",
                dev.name
            );
            assert_eq!(rt.live_load(1, path.as_ptr()), E_PLAN_FIT, "{}", dev.name);
            assert_eq!(
                pools(&mut rt),
                before,
                "{}: no claim and no arena is left",
                dev.name
            );
            assert!(!rt.manager().unwrap().live().contains(PackageId(1)));
            assert_eq!(records::module(1).used, 0, "{}: no record", dev.name);
            assert!(
                !l.p.calls.borrow()[writes..]
                    .iter()
                    .any(|c| matches!(c, PlatformCall::Write { .. } | PlatformCall::Word { .. })),
                "{}: nothing is written",
                dev.name
            );
        }
        let _ = clean_state();
    }
}

#[test]
fn a_module_that_only_opens_a_pool_fits_with_every_client_taken() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        assert_eq!(claim_in_header(dev, &TRACK_SELECT), 0, "{}", dev.name);
        let image = Image::read(dev, "emulator");
        unsafe {
            let (mut l, plan) = planned(dev, &image, &[&TRACK_SELECT], &SERVICES);
            let rec = boot_record(&[TRACK_SELECT.leaf]);
            let mut rt = Box::new(Runtime::new(&mut l as *mut _));
            let _dsp = dsp_env(dev, &l, &plan);
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            take_every_client(&mut rt);
            // the check of its load against the full pool (its own file in its own record)
            let path = std::format!("modules/{}.dkm\0", TRACK_SELECT.leaf).into_bytes();
            assert_eq!(rt.reload_check(0, path.as_ptr()), OK, "{}", dev.name);
        }
        let _ = clean_state();
    }
}
