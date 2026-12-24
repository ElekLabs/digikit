use super::{Op, Refusal, TrigEdit};
use crate::pattern::step_set::StepSet;
use crate::pattern::trigs::TrackTrigs;
use crate::shaping::step_mask::StepMask;

fn steps(list: &[u32]) -> StepSet {
    list.iter().fold(StepSet::default(), |all, &s| all.with(s))
}

fn none() -> StepSet {
    StepSet::default()
}

fn ops(edit: &TrigEdit) -> std::vec::Vec<(u32, Op)> {
    edit.ops().collect()
}

#[test]
fn a_step_in_two_sets_is_refused() {
    assert_eq!(
        TrigEdit::new(steps(&[3]), steps(&[3]), none()),
        Err(Refusal::Overlap)
    );
    assert_eq!(
        TrigEdit::new(steps(&[3]), StepSet::default(), steps(&[3, 4])),
        Err(Refusal::Overlap)
    );
    assert_eq!(
        TrigEdit::new(StepSet::default(), steps(&[127]), steps(&[127])),
        Err(Refusal::Overlap)
    );
    assert!(TrigEdit::new(steps(&[1]), steps(&[2]), steps(&[3])).is_ok());
}

#[test]
fn a_step_at_or_past_the_length_is_refused() {
    let edit = TrigEdit::new(steps(&[15]), none(), steps(&[3])).unwrap();
    assert_eq!(edit.within(16), Ok(()));
    assert_eq!(edit.within(15), Err(Refusal::PastLength));
    let last = TrigEdit::new(StepSet::default(), steps(&[127]), none()).unwrap();
    assert_eq!(last.within(128), Ok(()));
    assert_eq!(last.within(127), Err(Refusal::PastLength));
    assert_eq!(
        TrigEdit::default().within(0),
        Ok(()),
        "an empty edit is within any length"
    );
}

#[test]
fn the_masks_of_the_sdk_are_the_steps_by_bit_and_byte() {
    let mut set = [0u8; 16];
    set[0] = 0b0000_0010; // step 1
    set[15] = 0b1000_0000; // step 127
    let edit = TrigEdit::from_masks(set, [0; 16], [0; 16]).unwrap();
    assert_eq!(ops(&edit), [(1, Op::Set), (127, Op::Set)]);
}

#[test]
fn changing_drops_what_would_not_change() {
    // trigs on 1, 2, 3; step 3 muted already
    let now = TrackTrigs::new(steps(&[1, 2, 3]), steps(&[3]));
    let edit = TrigEdit::new(steps(&[1, 4]), steps(&[2, 5]), steps(&[3, 6, 2 + 8])).unwrap();
    let live = edit.changing(&now);
    // set 1 (a plain trig is there) and mute 3 (muted) and mute 6 (no trig) and clear 5 (no trig) drop out
    assert_eq!(ops(&live), [(2, Op::Clear), (4, Op::Set)]);
    // a set on the muted trig stays: it unmutes
    let unmute = TrigEdit::new(steps(&[3]), none(), none()).unwrap();
    assert_eq!(ops(&unmute.changing(&now)), [(3, Op::Set)]);
}

#[test]
fn an_edit_made_twice_does_nothing_the_second_time() {
    let mut now = TrackTrigs::new(steps(&[1, 2]), none());
    let edit = TrigEdit::new(steps(&[4]), steps(&[1]), steps(&[2])).unwrap();
    for (step, op) in edit.changing(&now).ops() {
        let bit = steps(&[step]);
        now = match op {
            Op::Set => TrackTrigs::new(now.trigs().or(&bit), now.muted().without(&bit)),
            Op::Clear => TrackTrigs::new(now.trigs().without(&bit), now.muted()),
            Op::Mute => TrackTrigs::new(now.trigs(), now.muted().or(&bit)),
        };
    }
    assert!(edit.changing(&now).is_empty());
}

#[test]
fn a_mute_of_a_trig_that_is_muted_or_absent_is_dropped_and_a_set_of_a_plain_trig_too() {
    let now = TrackTrigs::new(steps(&[0, 1]), steps(&[1]));
    assert!(TrigEdit::new(steps(&[0]), none(), none())
        .unwrap()
        .changing(&now)
        .is_empty());
    assert!(TrigEdit::new(none(), none(), steps(&[1, 9]))
        .unwrap()
        .changing(&now)
        .is_empty());
    assert!(TrigEdit::new(none(), steps(&[9]), none())
        .unwrap()
        .changing(&now)
        .is_empty());
}

#[test]
fn the_steps_come_lowest_first_with_what_is_done_to_each() {
    let edit = TrigEdit::new(steps(&[9]), steps(&[0]), steps(&[5])).unwrap();
    assert_eq!(ops(&edit), [(0, Op::Clear), (5, Op::Mute), (9, Op::Set)]);
}

#[test]
fn mute_rested_takes_the_steps_the_mask_rests_below_the_length() {
    let mut mask = [0xffu8; 16];
    mask[0] = 0b1111_0110; // steps 0 and 3 rest
    mask[1] = 0b1111_1110; // step 8 rests
    let edit = TrigEdit::mute_rested(&StepMask::new(mask, 0), 16);
    assert_eq!(ops(&edit), [(0, Op::Mute), (3, Op::Mute), (8, Op::Mute)]);
    assert_eq!(
        ops(&TrigEdit::mute_rested(&StepMask::new(mask, 0), 8)),
        [(0, Op::Mute), (3, Op::Mute)],
        "no step past the length"
    );
}

#[test]
fn mute_rested_indexes_the_mask_by_step_modulo_the_list_as_the_step_masks_do() {
    let mut mask = [0xffu8; 16];
    mask[0] = 0b1111_1110; // position 0 rests
    let edit = TrigEdit::mute_rested(&StepMask::new(mask, 4), 16);
    assert_eq!(
        ops(&edit),
        [(0, Op::Mute), (4, Op::Mute), (8, Op::Mute), (12, Op::Mute)]
    );
    assert!(edit.within(16).is_ok());
}

#[test]
fn mute_rested_of_a_full_track_covers_all_128_steps() {
    let edit = TrigEdit::mute_rested(&StepMask::new([0; 16], 0), 128);
    assert_eq!(edit.ops().count(), 128);
    assert_eq!(edit.within(128), Ok(()));
}
