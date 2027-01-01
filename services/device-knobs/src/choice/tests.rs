use super::*;

fn range(min: i32, max: i32) -> ParameterRange {
    ParameterRange { min, max, def: min }
}

#[test]
fn a_knob_that_the_encoder_steps_is_a_choice_and_one_that_it_turns_is_a_number() {
    assert!(is_choice(Some(true), &range(0, 0x600)));
    assert!(!is_choice(Some(false), &range(0, 0x7f00)));
}

#[test]
fn a_knob_of_two_states_and_one_that_is_not_known_are_choices() {
    assert!(is_choice(Some(false), &range(0, 0x100)));
    assert!(!is_choice(Some(false), &range(0, 0x200)));
    assert!(is_choice(None, &range(0, 0x7f00)));
}
