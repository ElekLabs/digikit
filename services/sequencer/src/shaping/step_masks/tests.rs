//! The logic is the private `Table`: no static, no lock.
use super::*;
use crate::shaping::step_mask::{StepMask, STEPS};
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

#[test]
fn rests_reads_the_mask_in_force_without_changing_anything() {
    let mut t = Table::new();
    assert!(!t.rests(0, 5, 1, false), "no mask: nothing rests");
    t.publish(0, 1, mask(&[0, 4]), 0);
    assert!(
        t.rests(0, 5, 1, false),
        "the mask tagged for this pass rules it before any trig took it in force"
    );
    assert!(!t.rests(0, 4, 1, false));
    assert!(t.pending[0].held, "reading left the mask waiting");
    assert!(!t.in_force[0].held);
    assert_eq!(
        played(&mut t, 0, 1),
        [0, 4],
        "admits still takes it in force"
    );
    assert!(t.rests(0, 5, 1, false));
    assert!(
        t.rests(0, 5, 2, false),
        "it stays in force into the next pass"
    );
    assert_eq!(t.late[0], 0);
}

#[test]
fn a_mask_for_a_pass_to_come_does_not_rest_the_pass_playing_now() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[0]), 0);
    assert_eq!(played(&mut t, 0, 1), [0]);
    // the module heard pass 1 and published pass 2: the mask in force still rules pass 1
    t.publish(0, 2, mask(&[7]), 0);
    assert!(!t.rests(0, 0, 1, false), "step 0 plays in pass 1");
    assert!(
        t.rests(0, 7, 1, false),
        "step 7 is rested by the mask of pass 1, not shown as played by the waiting one"
    );
    assert!(!t.rests(0, 7, 2, false), "pass 2 reads the waiting mask");
    assert!(t.rests(0, 0, 2, false));
}

#[test]
fn a_late_mask_does_not_rest_and_is_not_counted_by_the_read() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[0]), 0);
    assert_eq!(played(&mut t, 0, 1), [0]);
    t.publish(0, 2, mask(&[5]), 0);
    // pass 3 runs: the mask of 2 is late, the one of 1 stays
    assert!(t.rests(0, 5, 3, false), "the mask in force rules pass 3");
    assert!(!t.rests(0, 0, 3, false));
    assert_eq!(t.late[0], 0, "only admits counts a late mask");
}

#[test]
fn rests_follows_the_list_count_like_admits() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[8]), 32);
    assert!(!t.rests(0, 40, 1, false));
    assert!(t.rests(0, 41, 1, false));
}

#[test]
fn a_released_track_and_a_track_outside_the_table_rest_nothing() {
    let mut t = Table::new();
    t.publish(3, 1, mask(&[0]), 0);
    assert!(t.rests(3, 1, 1, false));
    t.clear(3);
    assert!(!t.rests(3, 1, 1, false), "released");
    assert!(!t.rests(99, 1, 1, false), "outside the table");
}

#[test]
fn a_mask_published_for_pass_zero_is_kept_apart_and_every_start_plays_it() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[3]), 0);
    t.publish(0, 0, mask(&[0, 4]), 0);
    assert!(t.pending[0].held, "the mask of pass 1 still waits");
    assert_eq!(t.pending[0].pass, 1);
    assert_eq!(played(&mut t, 0, 0), [0, 4]);
    // the pass counter starts over at the next PLAY: pass 0 again, the same mask
    assert_eq!(played(&mut t, 0, 0), [0, 4], "not used up");
    assert_eq!(played(&mut t, 0, 1), [3], "pass 1 plays its own mask");
    assert_eq!(
        played(&mut t, 0, 0),
        [0, 4],
        "and the next start plays it again"
    );
}

#[test]
fn a_mask_in_force_from_an_earlier_run_is_not_played_at_pass_zero() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[7]), 0);
    assert_eq!(played(&mut t, 0, 1), [7]);
    // the run ends; the counter starts over and no mask for pass 0 was published
    assert_eq!(
        played(&mut t, 0, 0).len(),
        16,
        "pass 0 with no first mask plays as programmed"
    );
    assert!(!t.rests(0, 9, 0, false), "and rests nothing");
    t.publish(0, 0, mask(&[2]), 0);
    assert_eq!(played(&mut t, 0, 0), [2]);
    assert!(t.rests(0, 7, 0, false));
    assert!(!t.rests(0, 2, 0, false));
}

#[test]
fn the_first_mask_is_replaced_by_an_edit_and_gone_when_the_track_is_released() {
    let mut t = Table::new();
    t.publish(0, 0, mask(&[1]), 0);
    t.publish(0, 0, mask(&[2, 3]), 0);
    assert_eq!(played(&mut t, 0, 0), [2, 3], "the edit replaced it");
    t.clear(0);
    assert_eq!(played(&mut t, 0, 0).len(), 16, "released: all trigs play");
    t.publish(1, 0, mask(&[1]), 0);
    t = Table::new();
    assert_eq!(played(&mut t, 1, 0).len(), 16, "a service restart drops it");
}

#[test]
fn the_first_pass_mask_is_in_force_for_a_late_second_mask() {
    let mut t = Table::new();
    t.publish(0, 0, mask(&[6]), 0);
    assert_eq!(played(&mut t, 0, 0), [6]);
    // no mask arrived for pass 1: the one that played pass 0 stays
    assert_eq!(played(&mut t, 0, 1), [6]);
}

#[test]
fn the_first_mask_follows_the_list_count_like_the_others() {
    let mut t = Table::new();
    t.publish(0, 0, mask(&[8]), 32);
    assert!(!t.rests(0, 40, 0, false));
    assert!(t.rests(0, 41, 0, false));
}

#[test]
fn rests_stopped_shows_the_first_mask_and_nothing_without_one() {
    let mut t = Table::new();
    t.publish(0, 1, mask(&[0]), 0);
    assert_eq!(played(&mut t, 0, 1), [0]);
    assert!(
        !t.rests(0, 5, 0, true),
        "no first mask: the next start plays as programmed, whatever pass last played"
    );
    t.publish(0, 0, mask(&[5]), 0);
    assert!(
        !t.rests(0, 5, 0, true),
        "the first mask rules a stopped track"
    );
    assert!(t.rests(0, 0, 0, true));
}

#[test]
fn shown_gives_the_first_mask_when_stopped_and_the_ruling_one_otherwise() {
    let mut t = Table::new();
    assert!(t.shown(0, 1, false).is_none(), "no mask");
    t.publish(0, 0, mask(&[1]), 0);
    t.publish(0, 1, mask(&[2]), 8);
    assert_eq!(
        t.shown(0, 0, false).map(|m| m.mask),
        Some(StepMask::new(mask(&[1]), 0))
    );
    assert_eq!(
        t.shown(0, 1, false).map(|m| m.mask),
        Some(StepMask::new(mask(&[2]), 8))
    );
    assert_eq!(
        t.shown(0, 1, true).map(|m| m.mask),
        Some(StepMask::new(mask(&[1]), 0)),
        "stopped: the first"
    );
    assert!(t.shown(99, 1, false).is_none());
}
