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
        let mut change = RouteChange::new();
        change.row = 1;
        change.save_route(&core, &effects, &mut RouteView, Route::Send);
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
        change.save_route(&core, &effects, &mut RouteView, Route::Master);
        assert_eq!(put(b"fx/route/mod1"), Some(std::vec![0]));
        RouteView.reset();
    }
}

/// A send cell is one unit of the service's `send_slots` pool while an effect holds it: claims past the pool's limit are refused, and a returned unit can be taken again.
#[test]
fn a_send_cell_is_a_unit_of_the_pool_while_held() {
    use dkrt_test_support::FakeCore;
    let core = FakeCore::new();
    core.pool_limit.set(Some(2));
    // SAFETY: all-zero bytes are the start state of the owner
    let s: Sends = unsafe { core::mem::zeroed() };
    let held = |core: &FakeCore| core.pool_claims.borrow().iter().map(|c| c.2).sum::<u32>();
    assert!(s.claim_cell(&core));
    assert!(s.claim_cell(&core));
    assert!(!s.claim_cell(&core), "the third cell is past the limit");
    assert_eq!(held(&core), 2);
    s.release_cell(&core);
    assert_eq!(held(&core), 1);
    assert!(s.claim_cell(&core));
    s.release_cell(&core);
    s.release_cell(&core);
    assert_eq!(
        held(&core),
        0,
        "every cell given back leaves nothing claimed"
    );
}
