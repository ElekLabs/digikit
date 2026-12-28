//! The pool `samples.clients` over the real packed outputs: a module with a track table claims one client in its header, a load that does not fit is refused by the pool's name before anything is
//! placed, a claim without its pool is refused, and a module that only opens a pool (`track-select`) claims none where a DSP plays the samples, so it loads with every client taken.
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

/// Renames the pool `clients` in the header table of `file` to a name nothing has: the samples service of before the pool (it declares none), or a module of before
/// the claim (it claims none that exists).
fn without_the_pool(file: &mut [u8]) {
    let field = |at: u32| {
        let at = at as usize;
        u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize
    };
    let (off, len) = (field(dkheader::H_REG_OFF), field(dkheader::H_REG_SIZE));
    let mut renamed = 0;
    for word in file[off..off + len].chunks_exact_mut(4) {
        if word == name_hash("clients").to_be_bytes() {
            word.copy_from_slice(&name_hash("before the pool").to_be_bytes());
            renamed += 1;
        }
    }
    assert!(renamed > 0, "the file names the pool");
}

/// The limit of the pool `clients`.
fn claim_limit(pools: &[PoolReport]) -> u32 {
    pools
        .iter()
        .find(|r| r.pool().name() == name_hash("clients"))
        .map_or(0, |r| r.limit())
}

/// Takes every client that is left, as the service does at run time for a module (the one of the first selection index).
fn take_every_client(rt: &mut Runtime) {
    let pool = pools(rt)
        .into_iter()
        .find(|r| r.pool().name() == name_hash("clients"))
        .expect("the samples service declares its pool");
    let m = rt.manager().unwrap();
    for place in pool.used()..pool.limit() {
        m.claim_for(
            name_hash("samples"),
            name_hash("clients"),
            PackageId(0),
            place as u8,
        )
        .expect("the samples service is up")
        .expect("what is left fits");
    }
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
            // who the menu says has it
            let (samples, clients) = (name_hash("samples"), name_hash("clients"));
            let (module, units) = crate::package::lifecycle::holder_of(&mut rt, samples, clients)
                .expect("the clients are held");
            assert!(module.starts_with(b"test/track-select\0"), "{}", dev.name);
            assert_eq!(units, claim_limit(&before), "{}", dev.name);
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
fn a_loaded_sample_machine_holds_one_client_of_the_pool() {
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let _g = clean();
        let image = Image::read(dev, "emulator");
        unsafe {
            let (mut l, plan) = planned(dev, &image, &[&TRACK_SELECT, &SAMPLE_TABLE], &SERVICES);
            let mut rows_words = image.words("rows_info");
            rows_words.resize(128, 0);
            let _rows = crate::package::cleanup_tests::RowsInfoGuard::set(rows_words.as_ptr());
            l.m.real_rows = true;
            let _dsp = dsp_env(dev, &l, &plan);
            let rec = boot_record(&[TRACK_SELECT.leaf, SAMPLE_TABLE.leaf]);
            let mut rt = Box::new(Runtime::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            assert_eq!(
                crate::boot::rows().results[1],
                LOADING,
                "{}: the sample machine loads",
                dev.name
            );
            let used = pools(&mut rt)
                .iter()
                .find(|r| r.pool().name() == name_hash("clients"))
                .expect("the samples service declares its pool")
                .used();
            assert_eq!(used, 1, "{}", dev.name);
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

/// The limit is a number in the file of the samples service, the one of its device: the profile table of the image is not read, so an image of before the pool, whose
/// profile lacks the key, holds the same limit.
#[test]
fn the_packed_samples_service_carries_the_number_of_its_device() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let table = table_of(&packed(dev, "samples", "dks", "core/services/samples"));
        let pool = PackageHeader::parse(&table).unwrap().resource(0).unwrap();
        let clients = dkrt_abi::profiles::limits(dev.profile.id)
            .iter()
            .find(|k| k.0 == name_hash("sample_clients"))
            .map(|k| k.1);
        assert_eq!(
            (pool.name, pool.limit_src, Some(pool.limit)),
            (name_hash("clients"), dkheader::limit_src::NUMBER, clients),
            "{}",
            dev.name
        );
    }
}

/// The four mixes of files with and without the pool, with every client taken where there is a pool: a module that claims is refused, by the full pool or by the
/// missing one. The verdict is the package manager's check of a live load (the host runs no `init`, so no machine is declared here).
#[test]
fn a_claiming_module_is_judged_with_the_pool_and_without_it() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let image = Image::read(dev, "emulator");
        for (old_service, old_module, verdict) in [
            (false, false, E_PLAN_FIT),
            // a claim that no service declares a pool for is refused, whichever side has the other name (a runtime with this rule refuses service files of before
            // the pool by their ABI as well)
            (false, true, E_MISSING),
            (true, false, E_MISSING),
            (true, true, OK),
        ] {
            let case = std::format!(
                "{}: old samples.dks {old_service}, old module {old_module}",
                dev.name
            );
            unsafe {
                let modules = [&TRACK_SELECT, &SAMPLE_TABLE];
                let mut files = card_of(dev, &modules, &SERVICES);
                for (path, bytes) in &mut files {
                    let old = (old_service && path.as_str() == "services/samples.dks")
                        || (old_module
                            && path.as_str() == std::format!("modules/{}.dkm", SAMPLE_TABLE.leaf));
                    if old {
                        without_the_pool(bytes);
                        // the file's hash covers its header table
                        seal(bytes);
                    }
                }
                let (mut l, plan) = planned_over(dev, &image, &modules, files);
                let _dsp = dsp_env(dev, &l, &plan);
                // `track-select` brings the samples service up; the sample machine is checked as a live load
                let rec = boot_record(&[TRACK_SELECT.leaf]);
                let mut rt = Box::new(Runtime::new(&mut l as *mut _));
                rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
                assert_eq!(rt.refusal(0), None, "{case}");
                let has_pool = pools(&mut rt)
                    .iter()
                    .any(|r| r.pool().name() == name_hash("clients"));
                assert_eq!(has_pool, !old_service, "{case}");
                if has_pool {
                    take_every_client(&mut rt);
                }
                let path = std::format!("modules/{}.dkm\0", SAMPLE_TABLE.leaf).into_bytes();
                assert_eq!(rt.live_check_load(1, path.as_ptr()), verdict, "{case}");
            }
            let _ = clean_state();
        }
    }
}
