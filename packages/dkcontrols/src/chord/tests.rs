use super::*;
use crate::EventFlags;

fn key(control: Control, bits: u8) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(bits))
}

#[test]
fn an_exact_chord_names_one_key_and_a_group_every_key_of_the_role() {
    let exact = Chord::new(Control::Page(2), 0, 0);
    let group = Chord::group(Control::Page(2), 0, 0);
    assert!(exact.matches(&key(Control::Page(2), 0)));
    assert!(!exact.matches(&key(Control::Page(3), 0)));
    assert!(group.matches(&key(Control::Page(3), 0)));
    assert!(!group.matches(&key(Control::Trig(2), 0)));
    assert!(!exact.is_group() && group.is_group());
}

#[test]
fn a_chord_needs_every_set_bit_and_no_clear_bit() {
    let down_without_func = Chord::new(Control::Yes, EventFlags::DOWN, EventFlags::FUNC);
    assert!(down_without_func.matches(&key(Control::Yes, EventFlags::DOWN)));
    assert!(down_without_func.matches(&key(Control::Yes, EventFlags::DOWN | EventFlags::REPEAT)));
    assert!(!down_without_func.matches(&key(Control::Yes, 0)));
    assert!(!down_without_func.matches(&key(Control::Yes, EventFlags::DOWN | EventFlags::FUNC)));
    let both = Chord::new(Control::Yes, EventFlags::DOWN | EventFlags::FUNC, 0);
    assert!(!both.matches(&key(Control::Yes, EventFlags::DOWN)));
    assert!(both.matches(&key(Control::Yes, EventFlags::DOWN | EventFlags::FUNC)));
}

#[test]
fn a_chord_with_no_bits_matches_every_flag_word_of_its_key() {
    let any = Chord::new(Control::No, 0, 0);
    for bits in 0..=u8::MAX {
        assert!(any.matches(&key(Control::No, bits)));
    }
}

#[test]
#[should_panic(expected = "range of its role")]
fn a_chord_refuses_a_key_index_past_its_role() {
    let _ = Chord::new(Control::Trig(16), 0, 0);
}
