use super::amounts::words_of;
use super::*;
use crate::effects::fixture::{effect, loaded, ROUTE_MASTER};
use crate::image::send_layout::*;
use crate::route::Route;
use crate::route_change::RouteChange;
use crate::route_view::RouteView;

/// The four DSP amount words take the 16 track amounts as bytes: track t is byte t % 4 of word t / 4 (low byte first).
#[test]
fn send_amounts_are_packed_four_tracks_to_a_word() {
    let mut a = [0u8; AMOUNTS];
    a[0] = 1;
    a[1] = 2;
    a[3] = 127;
    a[4] = 5;
    a[15] = 9;
    assert_eq!(words_of(&a), [0x7f00_0201, 5, 0, 9 << 24]);
    assert_eq!(words_of(&[0; AMOUNTS]), [0; 4]);
}

/// The saved send value is the 16 amount bytes (track 1 first) under `fx/send/<id>`; the route is one byte under `fx/route/<id>` (1 send, 0 master). The device test
/// `fx-track-route` used to read both from the card after two turns of the knob (amounts 40 and 100).
#[test]
fn the_saved_send_value_is_the_packed_amounts_and_the_route_is_one_byte() {
    use dkrt_test_support::FakeCore;
    let _g = crate::test_lock::hold();
    let core = FakeCore::new();
    let effects = loaded(&[(1, effect(1, b"mod1", ROUTE_MASTER, ROUTE_MASTER, false))]);
    unsafe {
        let mut s: std::boxed::Box<Sends> = std::boxed::Box::new(core::mem::zeroed());
        s.amt[1][0] = 40;
        s.amt[1][1] = 100;
        s.put_amounts(&core, effects.effect(1).unwrap(), 1);
        let mut view = RouteView::new();
        let mut change = RouteChange::new();
        change.row = 1;
        change.save_route(&core, &effects, &mut view, Route::Send);
        let put = |key: &[u8]| {
            core.settings
                .borrow()
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let mut want = std::vec![40u8, 100];
        want.resize(AMOUNTS, 0);
        assert_eq!(put(b"fx/send/mod1"), Some(want));
        assert_eq!(put(b"fx/route/mod1"), Some(std::vec![1]));
        change.save_route(&core, &effects, &mut view, Route::Master);
        assert_eq!(put(b"fx/route/mod1"), Some(std::vec![0]));
    }
}

/// A send-only effect in an image with no send page is refused (`E_PLAN_FIT`) and the one error log entry says the *page* is missing, not a slot of it.
#[test]
fn a_send_only_effect_in_an_image_without_a_send_page_is_refused_and_logged_as_a_missing_page() {
    use crate::effects::fixture::ROUTE_SEND;
    use dkrt_test_support::{FakeCore, ServiceCall};
    let _g = crate::test_lock::hold();
    // SAFETY: the lock is held: no other test uses the bound table
    unsafe { crate::image::PageTable.unbind() };
    let core = FakeCore::new();
    let mut effect = effect(1, b"mod1", ROUTE_SEND, ROUTE_SEND, false);
    let mut sends: std::boxed::Box<Sends> = std::boxed::Box::new(unsafe { core::mem::zeroed() });
    let r = unsafe { sends.lease(&core, 1, &mut effect, c"TAB".as_ptr().cast()) };
    assert_eq!(r, dkrt_sdk::E_PLAN_FIT);
    let said: std::vec::Vec<_> = core
        .calls()
        .iter()
        .filter_map(|c| match c {
            ServiceCall::Log { kind, args, .. } if *kind == dkrt_sdk::logk::MOD_LOG => Some(*args),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [[
            0x6678_3a20,
            0x6e6f_2073,
            0x656e_6420,
            u32::from_be_bytes(*b"page"),
            1
        ]],
        "`fx: no send page`, for the effect row"
    );
}

/// A write of the amounts that the settings refuse is logged with its status.
#[test]
fn a_refused_save_of_the_send_amounts_is_logged_with_its_status() {
    use dkrt_sdk::proto::E_SET_FULL;
    use dkrt_test_support::{FakeCore, ServiceCall};
    let _g = crate::test_lock::hold();
    let core = FakeCore::new();
    core.put_result.set(E_SET_FULL);
    let effect = effect(1, b"mod1", ROUTE_MASTER, ROUTE_MASTER, false);
    // SAFETY: the lock is held
    unsafe {
        let mut sends: std::boxed::Box<Sends> = std::boxed::Box::new(core::mem::zeroed());
        sends.put_amounts(&core, &effect, 1);
    }
    let said: std::vec::Vec<_> = core
        .calls()
        .iter()
        .filter_map(|c| match c {
            ServiceCall::Log { kind, args, .. } if *kind == dkrt_sdk::logk::MOD_LOG => {
                Some(args[4] as i32)
            }
            _ => None,
        })
        .collect();
    assert_eq!(said, [E_SET_FULL]);
}
