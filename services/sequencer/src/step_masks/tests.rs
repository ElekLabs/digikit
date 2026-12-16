//! The logic is the private `Table`: no static, no lock.
use super::*;
use std::vec::Vec;

/// A mask with the steps of `steps` set.
fn mask(steps: &[u32]) -> [u8; MASK_BYTES] {
    let mut m = [0; MASK_BYTES];
    for s in steps {
        m[(*s / 8) as usize] |= 1 << (s % 8);
    }
    m
}

fn played(table: &mut Table, track: usize, pass: u32) -> Vec<u32> {
    (0..16).filter(|&s| table.admits(track, s, pass)).collect()
}

#[test]
fn a_mask_for_the_next_pass_takes_effect_at_that_pass_and_not_before() {
    let mut t = Table::new();
    t.publish(2, 8, mask(&[0, 4, 8, 12]), 0);
    assert_eq!(played(&mut t, 2, 7).len(), 16, "pass 7 plays as programmed");
    assert_eq!(played(&mut t, 2, 8), [0, 4, 8, 12]);
    assert_eq!(
        played(&mut t, 2, 9),
        [0, 4, 8, 12],
        "the mask stays in force until another takes its place"
    );
    assert_eq!(
        played(&mut t, 3, 8).len(),
        16,
        "another track is unaffected"
    );
}

#[test]
fn a_late_mask_leaves_the_previous_one_in_force_and_is_counted_for_its_track() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[0]), 0);
    assert_eq!(played(&mut t, 0, 1), [0]);
    t.publish(0, 2, mask(&[5]), 0);
    // the module was late: pass 3 runs with a mask tagged 2
    assert_eq!(played(&mut t, 0, 3), [0], "the earlier mask stays");
    assert_eq!((t.late[0], t.late[1]), (1, 0));
}

#[test]
fn a_step_bit_decides_and_a_step_past_the_mask_plays() {
    let mut t = Table::new();
    t.publish(1, 1, mask(&[3, 127]), 0);
    assert!(t.admits(1, 3, 1));
    assert!(!t.admits(1, 4, 1));
    assert!(t.admits(1, 127, 1));
    assert!(!t.admits(1, 126, 1));
    assert!(
        t.admits(1, STEPS, 1),
        "a step the mask does not cover plays"
    );
    assert!(t.admits(99, 0, 1), "a track outside the table plays");
}

#[test]
fn clear_gives_the_track_all_its_steps_back() {
    let mut t = Table::new();
    t.publish(4, 1, mask(&[0]), 0);
    assert_eq!(played(&mut t, 4, 1), [0]);
    t.publish(4, 2, mask(&[1]), 0);
    t.clear(4);
    assert_eq!(
        played(&mut t, 4, 2).len(),
        16,
        "the mask in force and the waiting one are gone"
    );
}

#[test]
fn passes_compare_in_28_bits_across_the_wrap_at_2_pow_28() {
    let last = (1 << 28) - 1;
    let mut t = Table::new();
    t.publish(0, last, mask(&[2]), 0);
    assert_eq!(played(&mut t, 0, last), [2]);
    // a module that computed pass + 1 on a 32-bit number publishes 2^28: the pass 0 after the wrap
    t.publish(0, last + 1, mask(&[6]), 0);
    assert_eq!(played(&mut t, 0, 0), [6], "pass 0 follows pass 2^28 - 1");
    // the firmware counter itself runs on past 2^28
    t.publish(0, 5, mask(&[9]), 0);
    assert_eq!(played(&mut t, 0, (1 << 28) + 5), [9]);
    assert_eq!(t.late[0], 0);
    t.publish(0, 7, mask(&[1]), 0);
    assert_eq!(
        played(&mut t, 0, (1 << 28) + 8),
        [9],
        "a mask for pass 7 is late at pass 8 of the next lap"
    );
    assert_eq!(t.late[0], 1);
}

#[test]
fn a_mask_published_for_the_pass_after_comes_in_force_when_the_first_one_was_not_taken_yet() {
    let mut t = Table::new();
    // the module hears pass 3 begin and publishes the mask of pass 4; pass 4 is heard before the interrupt built a trig of it, so the mask of pass 5 follows at once
    t.publish(0, 4, mask(&[0]), 0);
    t.publish(0, 5, mask(&[8]), 0);
    assert_eq!(played(&mut t, 0, 4), [0], "pass 4 plays the mask tagged 4");
    assert_eq!(played(&mut t, 0, 5), [8], "pass 5 plays the mask tagged 5");
    assert_eq!(t.late[0], 0, "neither was late");
}

#[test]
fn a_step_past_the_list_count_follows_its_position_in_the_pass() {
    let mut t = Table::new();
    // a 64-step track with a list of 32: the builder's step runs 0..64, the pass is 32 positions
    t.publish(0, 1, mask(&[8]), 32);
    for step in [8, 40] {
        assert!(t.admits(0, step, 1), "step {step} is position 8");
    }
    for step in [9, 41, 63] {
        assert!(!t.admits(0, step, 1), "step {step} rests with its position");
    }
}

#[test]
fn a_count_that_does_not_divide_the_length_wraps_at_the_count() {
    let mut t = Table::new();
    // list of 5, track length 12: steps 5..9 are positions 0..4, 10 and 11 are 0 and 1
    t.publish(0, 1, mask(&[0, 3]), 5);
    let played: Vec<u32> = (0..12).filter(|&s| t.admits(0, s, 1)).collect();
    assert_eq!(played, [0, 3, 5, 8, 10]);
}

#[test]
fn a_track_with_no_list_indexes_the_mask_by_the_step() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[8]), 0);
    assert!(t.admits(0, 8, 1));
    assert!(!t.admits(0, 40, 1));
}

#[test]
fn each_mask_keeps_the_count_it_was_published_with() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[8]), 32);
    assert!(t.admits(0, 40, 1));
    // the list was cleared: the next mask has no count and indexes by step again
    t.publish(0, 2, mask(&[8]), 0);
    assert!(t.admits(0, 40, 1), "pass 1 keeps its own count");
    assert!(!t.admits(0, 40, 2));
    // the list changed to 16
    t.publish(0, 3, mask(&[8]), 16);
    assert!(t.admits(0, 24, 3));
    assert!(!t.admits(0, 41, 3));
}
