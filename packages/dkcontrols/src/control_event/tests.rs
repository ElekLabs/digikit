use super::*;

fn key(bits: u8) -> ControlEvent {
    ControlEvent::key(Control::Yes, EventFlags::from_bits(bits))
}

#[test]
fn the_first_press_is_a_down_that_is_no_repeat() {
    assert!(key(EventFlags::DOWN).first_press());
    assert!(!key(EventFlags::DOWN | EventFlags::REPEAT).first_press());
    assert!(!key(0).first_press());
    assert!(key(EventFlags::DOWN | EventFlags::REPEAT).down());
}

#[test]
fn a_tap_is_a_release_with_the_tap_flag() {
    assert!(key(EventFlags::TAP).tap());
    assert!(!key(0).tap());
    assert!(!key(EventFlags::DOWN | EventFlags::TAP).tap());
}

#[test]
fn a_turn_carries_its_delta_and_modifiers() {
    let turn = ControlEvent::turn(Control::Data(2), -3, true, false);
    assert_eq!(
        (turn.delta(), turn.coarse(), turn.pushed()),
        (-3, true, false)
    );
    assert_eq!(turn.control(), Control::Data(2));
}
