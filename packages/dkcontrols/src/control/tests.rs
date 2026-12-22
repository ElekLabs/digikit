use super::*;

/// Every key of every role, with the indices a role has (the crate has no allocator).
fn keys() -> [Control; KEY_SLOTS] {
    let mut all = [Control::Other; KEY_SLOTS];
    let named = [
        Control::Up,
        Control::Down,
        Control::Left,
        Control::Right,
        Control::Yes,
        Control::No,
        Control::Func,
        Control::Settings,
        Control::LevelPush,
    ];
    all[..9].copy_from_slice(&named);
    for n in 0..16u8 {
        all[9 + n as usize] = Control::Trig(n);
    }
    for n in 0..6u8 {
        all[25 + n as usize] = Control::Page(n);
    }
    for n in 0..8u8 {
        all[31 + n as usize] = Control::EncoderClick(n);
    }
    all
}

#[test]
fn every_key_has_its_own_slot_inside_the_slot_count() {
    let mut seen = [false; KEY_SLOTS];
    for key in keys() {
        let slot = key.key_slot().expect("a key has a slot");
        assert!(slot < KEY_SLOTS, "{key:?}");
        assert!(!seen[slot], "{key:?} shares slot {slot}");
        seen[slot] = true;
    }
    assert!(seen.iter().all(|s| *s), "a slot has no key");
}

#[test]
fn a_turn_and_an_index_past_the_role_have_no_slot() {
    assert_eq!(Control::Level.key_slot(), None);
    assert_eq!(Control::Data(0).key_slot(), None);
    assert_eq!(Control::Trig(16).key_slot(), None);
    assert_eq!(Control::Page(6).key_slot(), None);
    assert_eq!(Control::EncoderClick(8).key_slot(), None);
}
