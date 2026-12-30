//! Over the packed `local-ping` fixtures: a refused service reload keeps the jobs of every member, one that goes through waits for a running job and frees it all, and a
//! sweep leaves a service whose DSP side is not ready.
use super::assembly_tests::*;
use super::manager_assembly_tests::{id, local_ping_v2};
use super::*;
use crate::package::lifecycle::Rt;
use crate::package::reload::Change;

static DONE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

unsafe extern "C" fn step_once(_: *mut u8) -> i32 {
    0
}

unsafe extern "C" fn count_done(_: *mut u8, _: i32) {
    DONE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// One job of each member of the closure; `running`: the consumer's is on the worker.
unsafe fn post_jobs(running: bool) {
    crate::worker::test_reset();
    DONE.store(0, std::sync::atomic::Ordering::Relaxed);
    for rec in [0, PROVIDER_BASE] {
        let id = crate::worker::post(
            rec as u8 + 1,
            Some(step_once),
            Some(count_done),
            core::ptr::null_mut(),
        );
        assert!(id > 0);
    }
    if running {
        crate::worker::tick();
    }
}

unsafe fn pump() -> u32 {
    for _ in 0..6 {
        crate::worker::test_pump();
    }
    DONE.load(std::sync::atomic::Ordering::Relaxed)
}

#[test]
fn a_refused_service_reload_keeps_the_jobs_and_one_that_goes_through_waits_for_them() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let image = Image::read(dev, "emulator");
        unsafe {
            let (mut l, _plan) = planned(dev, &image, &[&LOCAL_PING_USER], &[LOCAL_PING]);
            let rec = boot_record(&[LOCAL_PING_USER.leaf]);
            let mut rt = Rt::new(&mut l as *mut _);
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            let path = std::format!("services/{}.dks\0", LOCAL_PING.leaf).into_bytes();
            l.m.files
                .iter_mut()
                .find(|(n, _)| n == &path[..path.len() - 1])
                .unwrap()
                .1 = local_ping_v2(dev);

            // the file is not on the card
            post_jobs(false);
            assert_eq!(
                rt.reload_closure(PROVIDER_BASE, b"services/not-there.dks\0".as_ptr()),
                Change::Unchanged(dkrt_sdk::E_NOT_FOUND),
                "{}",
                dev.name
            );
            assert_eq!(pump(), 2, "{}: bad file", dev.name);

            // the second member (the service) is not ready
            post_jobs(false);
            crate::package::dsp::col().mod_len[PROVIDER_BASE] = 256;
            crate::package::dsp::ds().phase = crate::package::dsp::PH_RETAINED;
            assert_eq!(
                rt.reload_closure(PROVIDER_BASE, path.as_ptr()),
                Change::Unchanged(dkrt_sdk::E_BUSY),
                "{}",
                dev.name
            );
            crate::package::dsp::ds().phase = crate::package::dsp::PH_IDLE;
            crate::package::dsp::col().mod_len[PROVIDER_BASE] = 0;
            assert_eq!(pump(), 2, "{}: member not ready", dev.name);

            // no room for the state the service hands over
            post_jobs(false);
            l.m.fail_alloc = Some(l.m.allocs + 1);
            assert_eq!(
                rt.reload_closure(PROVIDER_BASE, path.as_ptr()),
                Change::Unchanged(dkrt_sdk::E_NOMEM),
                "{}",
                dev.name
            );
            l.m.fail_alloc = None;
            assert_eq!(pump(), 2, "{}: no room", dev.name);

            // it goes through: the closure waits for the job on the worker, and no member hears of its jobs
            post_jobs(true);
            let mut change = rt.reload_closure(PROVIDER_BASE, path.as_ptr());
            assert_eq!(change, Change::Waiting, "{}", dev.name);
            for _ in 0..4 {
                crate::worker::test_pump();
                rt.dsp_step(crate::package::handlers::services());
                if change == Change::Waiting {
                    change = rt.reload_closure(PROVIDER_BASE, path.as_ptr());
                }
            }
            assert_eq!(change, Change::Over(OK), "{}", dev.name);
            assert_eq!(pump(), 0, "{}: no done into the old code", dev.name);
            let m = rt.manager().unwrap();
            assert!(
                m.live().contains(id(0)) && m.live().contains(id(PROVIDER_BASE)),
                "{}",
                dev.name
            );
            crate::worker::test_reset();
        }
        clean_state();
    }
}

#[test]
fn a_sweep_leaves_a_service_whose_dsp_rows_are_retained() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let image = Image::read(dev, "emulator");
        unsafe {
            let (mut l, _plan) = planned(dev, &image, &[&LOCAL_PING_USER], &[LOCAL_PING]);
            let rec = boot_record(&[LOCAL_PING_USER.leaf]);
            let mut rt = Rt::new(&mut l as *mut _);
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            assert_eq!(rt.unload(0), Change::Over(OK), "{}", dev.name);
            let service = id(PROVIDER_BASE);
            crate::package::dsp::col().mod_len[PROVIDER_BASE] = 256;
            crate::package::dsp::ds().phase = crate::package::dsp::PH_RETAINED;
            assert_eq!(rt.sweep(), dkrt_sdk::E_BUSY, "{}", dev.name);
            let m = rt.manager().unwrap();
            assert!(
                m.live().contains(service) && !m.is_leaving(service),
                "{}",
                dev.name
            );
            crate::package::dsp::ds().phase = crate::package::dsp::PH_IDLE;
            crate::package::dsp::col().mod_len[PROVIDER_BASE] = 0;
            assert_eq!(rt.sweep(), OK, "{}", dev.name);
            assert!(
                !rt.manager().unwrap().live().contains(service),
                "{}",
                dev.name
            );
        }
        clean_state();
    }
}
