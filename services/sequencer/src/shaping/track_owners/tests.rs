//! The claim logic is the private `Table`: no static, no lock. The verbs through the static (`TrackOwners`) take the lock.
use super::*;
use crate::TURN;
use dkrt_test_support::FakeCore;
use std::vec::Vec;

fn owners_of(t: &Table, tracks: usize) -> Vec<u8> {
    t.owner[..tracks].to_vec()
}

#[test]
fn a_claim_names_the_owner_of_each_track() {
    let mut t = Table::new();
    t.claim(3, 0b0110).unwrap();
    assert_eq!(owners_of(&t, 4), [0, 3, 3, 0]);
}

#[test]
fn a_second_module_cannot_take_a_track_and_gets_none_of_its_claim() {
    let mut t = Table::new();
    t.claim(1, 0b0010).unwrap();
    assert_eq!(
        t.claim(2, 0b0110),
        Err(ClaimConflict::new(1, 1)),
        "the refusal names the track and its owner"
    );
    assert_eq!(
        owners_of(&t, 3),
        [0, 1, 0],
        "the free track of the refused claim stays free"
    );
    t.claim(1, 0b0010)
        .expect("a track the module owns can be claimed again");
}

#[test]
fn release_frees_what_the_module_held_and_nothing_else() {
    let mut t = Table::new();
    t.claim(1, 0b0011).unwrap();
    t.claim(2, 0b1100).unwrap();
    assert_eq!(t.release(1), 0b0011);
    assert_eq!(t.release(1), 0, "idempotent");
    t.claim(5, 0b0011).expect("freed tracks can be claimed");
    assert_eq!(owners_of(&t, 4), [5, 5, 2, 2]);
}

#[test]
fn the_static_owner_gives_each_verb_one_masked_section() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    TrackOwners::clear(&core);
    TrackOwners::claim(&core, 1, 0b0011).unwrap();
    assert_eq!(TrackOwners::owner(&core, 1), 1);
    assert_eq!(
        TrackOwners::owner(&core, 99),
        0,
        "a track outside the table has no owner"
    );
    assert!(
        !TrackOwners::release_track(&core, 2, 0),
        "a track of another module stays"
    );
    assert!(TrackOwners::release_track(&core, 1, 0));
    assert_eq!(TrackOwners::release(&core, 1), 0b0010);
    TrackOwners::clear(&core);
}
