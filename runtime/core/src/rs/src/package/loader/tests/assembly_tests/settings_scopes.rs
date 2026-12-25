//! What a service file saves in each scope comes back after a reload: its side of the calls (`ImportCore`, what a `.dks` is built with) over the runtime's shims, the
//! settings record on a card, and the project service's own `.dkp` codec as the project layer.
use crate::package::settings_overlay;
use crate::settings as rt;
use crate::store_tests::Fixture;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::service::{SettingsOverlay, SETTINGS_OVERLAY_VERSION};
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_svc_project::dkp::{self, Image};
use dkrt_svc_rt::ImportCore;
use std::boxed::Box;
use std::sync::Mutex;

const DEVICE: u16 = 1;

/// The current project's image.
static PROJECT: Mutex<Image> = Mutex::new(Image::new());

unsafe fn bytes<'a>(at: *const u8, len: u32) -> &'a [u8] {
    core::slice::from_raw_parts(at, len as usize)
}

unsafe extern "C" fn get(
    id: *const u8,
    il: u32,
    key: *const u8,
    kl: u32,
    out: *mut u8,
    cap: u32,
) -> i32 {
    let out = core::slice::from_raw_parts_mut(out, cap as usize);
    dkp::get(
        &PROJECT.lock().unwrap().0,
        bytes(id, il),
        bytes(key, kl),
        out,
    )
}

unsafe extern "C" fn put(
    id: *const u8,
    il: u32,
    key: *const u8,
    kl: u32,
    value: *const u8,
    len: u32,
) -> i32 {
    let image = &mut PROJECT.lock().unwrap().0;
    match dkp::put(image, bytes(id, il), bytes(key, kl), bytes(value, len)) {
        Ok(_) => 0,
        Err(status) => status,
    }
}

unsafe extern "C" fn remove(id: *const u8, il: u32, key: *const u8, kl: u32) -> i32 {
    match dkp::remove(
        &mut PROJECT.lock().unwrap().0,
        bytes(id, il),
        bytes(key, kl),
    ) {
        Ok(_) => 0,
        Err(status) => status,
    }
}

static LAYER: SettingsOverlay = SettingsOverlay {
    version: SETTINGS_OVERLAY_VERSION,
    get,
    put,
    remove,
};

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
    let (lfo, fx) = (Owner::service(b"lfo"), Owner::fx());
    let route = b"route/test/fx";
    let mut out = [0u8; 8];
    unsafe {
        boot_record();
        dkp::reset(&mut PROJECT.lock().unwrap().0, DEVICE, 3, &[0; 16], 7);
        crate::dlog::set_source_for_test(1);
        settings_overlay::set(&LAYER);
        crate::dlog::set_source_for_test(0);
        assert_eq!(
            core.settings_put(Scope::Device, lfo, b"shapes", b"map"),
            Ok(())
        );
        assert_eq!(core.settings_put(Scope::Device, fx, route, b"d"), Ok(()));
        assert_eq!(core.settings_put(Scope::Project, fx, route, b"p"), Ok(()));

        // the reload: the record from the card, the project from the bytes of its file
        assert_eq!(rt::flush_if_dirty(), 0);
        boot_record();
        let file: Box<[u8]> = {
            let image = &mut PROJECT.lock().unwrap().0;
            dkp::seal(image, 1);
            image[..dkp::head_of(image).used as usize].into()
        };
        assert!(dkp::check(&file, DEVICE).is_ok());
        let mut loaded = Image::new();
        loaded.0[..file.len()].copy_from_slice(&file);
        *PROJECT.lock().unwrap() = loaded;

        assert_eq!(
            core.settings_get_from(Scope::Device, lfo, b"shapes", &mut out),
            Ok(3)
        );
        assert_eq!(&out[..3], b"map");
        assert_eq!(
            core.settings_get_from(Scope::Device, fx, route, &mut out),
            Ok(1)
        );
        assert_eq!(out[0], b'd');
        assert_eq!(
            core.settings_get_from(Scope::Project, fx, route, &mut out),
            Ok(1)
        );
        assert_eq!(out[0], b'p');
        assert_eq!(core.settings_get(fx, route, &mut out), Ok(1));
        assert_eq!(out[0], b'p', "the project's value applies");
        settings_overlay::withdraw(0);
    }
}
