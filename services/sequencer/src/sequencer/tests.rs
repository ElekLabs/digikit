use super::*;
use crate::silence::{Silence, MASK_BITS};
use dkrt_abi::profiles::{DN2, ST};
use dkrt_sdk::E_DECL_FULL;
use dkrt_test_support::FakeCore;
use std::sync::Mutex;

/// The silence mask is one static per process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn started(core: &FakeCore) -> Sequencer {
    let mut slot = MaybeUninit::uninit();
    Sequencer::start_in(core, &mut slot).expect("start");
    // SAFETY: start_in wrote it
    unsafe { slot.assume_init() }
}

/// `consumer` opens the service and skips `mask`.
fn skip(s: &mut Sequencer, core: &FakeCore, consumer: u8, mask: u32) -> Result<(), Status> {
    s.open(consumer)?;
    s.skip_tracks(core, consumer, mask)
}

fn silenced(core: &FakeCore) -> std::vec::Vec<u32> {
    (0..MASK_BITS)
        .filter(|&t| !Silence::admits(core, t))
        .collect()
}

#[test]
fn the_claims_of_two_modules_add_up_and_each_replaces_its_own() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    assert_eq!(silenced(&core), []);
    skip(&mut s, &core, 1, 0b0101).unwrap();
    skip(&mut s, &core, 2, 0b0110).unwrap();
    assert_eq!(silenced(&core), [0, 1, 2]);
    skip(&mut s, &core, 1, 0b1000).unwrap();
    assert_eq!(silenced(&core), [1, 2, 3]);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_bit_at_or_above_the_track_count_is_refused() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    for (profile, count) in [(DN2, 16), (ST, 12)] {
        let core = FakeCore::on_device(profile.id);
        let mut s = started(&core);
        s.open(1).unwrap();
        assert_eq!(s.skip_tracks(&core, 1, 1 << count), Err(E_RANGE));
        assert_eq!(silenced(&core), [], "a refused call changes nothing");
        s.skip_tracks(&core, 1, 1 << (count - 1)).unwrap();
        assert_eq!(silenced(&core), [count - 1]);
        Provider::<FakeCore>::stop(&mut s, &core);
    }
}

#[test]
fn a_device_without_a_profile_skips_no_track() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    let mut s = started(&core);
    s.open(1).unwrap();
    assert_eq!(s.skip_tracks(&core, 1, 1), Err(E_RANGE));
    s.skip_tracks(&core, 1, 0).unwrap();
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_full_table_is_refused() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    for consumer in 1..=crate::skip_claims::HOLDERS as u8 {
        skip(&mut s, &core, consumer, 1).unwrap();
    }
    assert_eq!(s.open(99), Err(E_DECL_FULL));
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_module_that_goes_gives_its_tracks_back_and_the_others_stay() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    skip(&mut s, &core, 1, 1 << 0).unwrap();
    skip(&mut s, &core, 2, 1 << 5).unwrap();
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    assert_eq!(
        silenced(&core),
        [5],
        "detach lifts only that module's claim"
    );
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn start_and_stop_leave_no_track_silenced() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    skip(&mut s, &core, 1, 1 << 7).unwrap();
    Provider::<FakeCore>::stop(&mut s, &core);
    assert_eq!(silenced(&core), [], "stop clears the mask");
    let mut s = started(&core);
    skip(&mut s, &core, 1, 1 << 7).unwrap();
    let _fresh = started(&core);
    assert_eq!(silenced(&core), [], "a start publishes nothing silenced");
}
