//! `Provider::let_go` on each way out of a module, over the real packed files of `local-payload` and its user: while another task is inside the module's rows, the module
//! is neither stopped nor freed, and a later pass finishes it. The service with the other task is a fixture row beside the packed ones.
use super::*;
use crate::package::fixture_provider::{Fixture as Row, Inside, INSIDE};
use crate::package::provider_rows;
use dkrt_abi::package::PackageId;
use std::sync::atomic::Ordering::Relaxed;

const USER: PackageId = PackageId(0);
/// The passes the other task stays inside: fewer than the pass limit of [`boot_run`].
const PASSES: u32 = 3;

/// Step the manager until the take-down of the module ends; the passes it took while the module's record was still in use.
unsafe fn passes_held(run: &mut Run, what: &str) -> u32 {
    let mut held = 0;
    while run.pm.restore_pending().is_some() {
        assert_eq!(records::module(0).used, 1, "{what}: not freed yet");
        held += 1;
        assert!(held <= PASSES + 1, "{what}: it does not end");
        run.pm.step().expect("something waits");
    }
    held
}

#[test]
fn every_way_out_of_a_module_waits_while_another_task_is_inside_its_rows() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let image = Image::read(dev, "emulator");
        for way in ["unload", "reload", "DSP failure", "failed load"] {
            let what = std::format!("{}: {way}", dev.name);
            unsafe {
                let (mut l, plan) = planned(
                    dev,
                    &image,
                    &[&LOCAL_PAYLOAD_USER],
                    &[LOCAL_PAYLOAD, LOCAL_PING],
                );
                if way == "failed load" {
                    // the owner of the first body refuses its install: the attach fails after the start
                    let at =
                        l.m.files
                            .iter_mut()
                            .find(|(n, _)| n.starts_with(b"modules/local-payload-user.dkm"))
                            .unwrap();
                    let t = table_of(&at.1);
                    let body = dkheader::PackageHeader::parse(&t)
                        .unwrap()
                        .payload(0)
                        .unwrap()
                        .offset as usize;
                    at.1[body] = dkrt_fixture_local_payload::REFUSE_INSTALL;
                    seal(&mut at.1);
                }
                let row = Row::of::<Inside>("inside").source();
                let beside = PROVIDER_BASE + 8;
                assert_eq!(provider_rows::add(beside, row, None), OK);
                INSIDE.store(if way == "failed load" { PASSES } else { 0 }, Relaxed);
                let mut run = boot_run(&mut l, &plan, &[&LOCAL_PAYLOAD_USER], true);
                for _ in 0..4 {
                    if way != "failed load" {
                        run.pm.step();
                    }
                }
                if way != "failed load" {
                    assert!(run.is_up(USER), "{what}");
                    INSIDE.store(PASSES, Relaxed);
                }
                match way {
                    "unload" => assert!(run.pm.unload(USER).is_err(), "{what}"),
                    "reload" => assert!(run.pm.reload(USER).is_err(), "{what}"),
                    "DSP failure" => assert!(run.pm.take_down_closure(USER).is_err(), "{what}"),
                    _ => {}
                }
                assert!(passes_held(&mut run, &what) > 0, "{what}: it waited");
                assert_eq!(INSIDE.load(Relaxed), 0, "{what}");
                assert_eq!(
                    records::module(0).used,
                    u32::from(way == "reload"),
                    "{what}"
                );
                provider_rows::remove(beside);
            }
            clean_state();
        }
    }
}
