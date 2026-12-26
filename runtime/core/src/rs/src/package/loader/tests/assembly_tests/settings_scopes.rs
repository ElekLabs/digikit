//! What a service file saves in each scope is what it reads after a reload: its side of the calls (`ImportCore`, what a `.dks` is built with) over the runtime's shims, the
//! settings record written to a card and read back, and a stand-in for the project service's layer (the core names no service crate; the `.dkp` codec's own reload is a test
//! of `services/project`).
use crate::settings::{self as rt, tests as layer};
use crate::store_tests::Fixture;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_svc_rt::ImportCore;

/// The record as a boot takes it from the card.
unsafe fn boot_record() {
    *core::ptr::addr_of_mut!(rt::DKRT_SET) = rt::State::INITIAL;
    rt::load();
}

#[test]
fn a_services_device_and_project_saves_are_both_read_back_after_a_reload() {
    // the card of the record; holds the test lock
    let _card = Fixture::new();
    let core = ImportCore;
    let (lfo, fx) = (Owner::service(b"lfo"), Owner::FX);
    let route = b"route/test/fx";
    let mut out = [0u8; 8];
    unsafe {
        layer::setup(true);
        boot_record();
        assert_eq!(
            core.settings_put(Scope::Device, &lfo, b"shapes", b"map")
                .result(),
            Ok(0)
        );
        assert_eq!(
            core.settings_put(Scope::Device, &fx, route, b"d").result(),
            Ok(0)
        );
        assert_eq!(
            core.settings_put(Scope::Project, &fx, route, b"p").result(),
            Ok(0)
        );
        assert_eq!(rt::flush_if_dirty(), 0);
        boot_record();
        assert_eq!(
            core.settings_get_from(Scope::Device, &lfo, b"shapes", &mut out)
                .result(),
            Ok(3)
        );
        assert_eq!(&out[..3], b"map");
        assert_eq!(
            core.settings_get_from(Scope::Device, &fx, route, &mut out)
                .result(),
            Ok(1)
        );
        assert_eq!(out[0], b'd', "the project write never reached the record");
        assert_eq!(core.settings_get(&fx, route, &mut out).result(), Ok(1));
        assert_eq!(out[0], b'p', "the project's value applies");
        assert_eq!(
            layer::overlay_value(b"~fx/route/test/fx"),
            Some(b"p".to_vec())
        );
        layer::teardown();
    }
}
