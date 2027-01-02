use super::*;

const R15: i32 = 15 << 8;
/// The `[digikit] id` of each device file: every role is checked on all three.
const DEVICES: [u32; 3] = [1, 2, 3];
/// The roles by their `DK_ROW_*` value.
const ENCODER: u32 = 0;
const ONOFF: u32 = 3;
const TUNE: u32 = 4;
const PLAY: u32 = 5;
const SLOT: u32 = 6;

/// The turn of a row on a knob at rest: the dead zone of 8 counts first (it drains the bucket 48 -> 24 and moves nothing), then the events of the list.
fn run<const N: usize>(s: &mut KnobTurns, k: usize, events: [i32; N]) -> [i32; N] {
    assert_eq!(s.turn(k, 0, 0, (8, false), 0, None), Some(0));
    let mut value = 0;
    let mut moved = [0; N];
    for (m, c) in moved.iter_mut().zip(events) {
        let next = s.turn(k, 0, 0, (c, false), value, None).unwrap();
        *m = next - value;
        value = next;
    }
    moved
}

#[test]
fn a_continuous_role_steps_by_class_b_a_stepped_role_by_class_d() {
    // finding 201: B is 3 counts a step with no lockout, D 6 counts a step with the lockout; a step is a unit, 256 words
    for d in DEVICES {
        let mut b = KnobTurns::new();
        b.set(0, 0, 127 << 8, d, ENCODER).unwrap();
        assert_eq!(run(&mut b, 0, [3, 3, 3]), [256, 256, 256], "device {d}");
        let mut st = KnobTurns::new();
        st.set(0, 0, 127 << 8, d, ONOFF).unwrap();
        assert_eq!(run(&mut st, 0, [3, 3, 6]), [0, 256, 0], "device {d}");
    }
}

#[test]
fn the_stepped_roles_step_alike_on_every_device() {
    // the device with id 3 has no stock stepped row for these (its copies are class B rows), the role still steps like a D row: 6 counts a step, the lockout after it
    for d in DEVICES {
        for role in [ONOFF, PLAY] {
            let mut s = KnobTurns::new();
            s.set(0, 0, 3 << 8, d, role).unwrap();
            assert_eq!(
                run(&mut s, 0, [5, 1, 6, 6, 6, 6]),
                [0, 256, 0, 0, 0, 256],
                "device {d} role {role}"
            );
        }
    }
}

#[test]
fn the_slot_role_steps_one_slot_for_four_counts_with_the_lockout() {
    // finding 201 X3: 4 counts a step, the dead zone of two events of 4, a step charges 48 and four events (72 -> 24) are swallowed; a step is one slot, 256 words
    for d in DEVICES {
        let mut s = KnobTurns::new();
        s.set(0, 0, R15, d, SLOT).unwrap();
        assert_eq!(
            s.turn(0, 0, 0, (8, false), 0, None),
            Some(0),
            "the dead zone of a knob at rest"
        );
        let mut value = 0;
        let mut moved = [0; 6];
        for m in moved.iter_mut() {
            let next = s.turn(0, 0, 0, (4, false), value, None).unwrap();
            *m = next - value;
            value = next;
        }
        assert_eq!(moved, [256, 0, 0, 0, 0, 256], "device {d}");
    }
}

#[test]
fn a_slot_steps_whole_slots_where_the_fine_tune_keeps_one_256th() {
    // class X3 steps 1 raw unit of the stock row, which holds whole slots: 256 module words. Class A (tune) steps 1 raw unit of a row that holds words: 1 word.
    for d in DEVICES {
        let mut slot = KnobTurns::new();
        slot.set(0, 0, R15, d, SLOT).unwrap();
        assert_eq!(run(&mut slot, 0, [4]), [256], "device {d}");
        let mut tune = KnobTurns::new();
        tune.set(0, 0, 124 << 8, d, TUNE).unwrap();
        // a step a count, 1 raw word (the normal part has no x256)
        assert_eq!(run(&mut tune, 0, [1]), [1], "device {d}");
        // a coarse event counts 3 (12 on the device with id 3) times and steps whole units (x256): 1 step, 4 on the device with id 3
        let mut coarse = KnobTurns::new();
        coarse.set(0, 0, 124 << 8, d, TUNE).unwrap();
        assert_eq!(coarse.turn(0, 0, 0, (8, false), 0, None), Some(0));
        let steps = if d == 3 { 4 } else { 1 };
        assert_eq!(
            coarse.turn(0, 0, 0, (1, true), 0, None),
            Some(steps * 256),
            "device {d}"
        );
    }
}

#[test]
fn a_device_or_role_without_feel_data_fails_and_leaves_the_row_as_it_was() {
    let mut s = KnobTurns::new();
    s.set(0, 0, R15, DEVICES[0], ENCODER).unwrap();
    assert_eq!(
        s.set(0, 0, 3, 99, ENCODER),
        Err(FeelMissing {
            device: 99,
            row: ENCODER
        })
    );
    assert_eq!(
        s.set(0, 0, 3, DEVICES[0], 99),
        Err(FeelMissing {
            device: DEVICES[0],
            row: 99
        })
    );
    assert_eq!(s.range(0), Some((0, R15)));
}

#[test]
fn set_gives_a_row_a_fresh_motion_and_the_row_settles_itself_from_the_clock() {
    let mut s = KnobTurns::new();
    s.set(0, 0, R15, DEVICES[0], ENCODER).unwrap();
    // 8 counts at the dead zone of a knob at rest: swallowed, the bucket drains from 48 to 24
    assert_eq!(s.turn(0, 0, 0, (8, false), 0, None), Some(0));
    assert_eq!(s.turn(0, 0, 0, (3, false), 0, None), Some(256));
    // the same turn 5 s later finds the knob at rest again (no tick between): the dead zone swallows again
    assert_eq!(s.turn(0, 0, 5 * 1500, (8, false), 0, None), Some(0));
    // a new `set` starts a motion at rest whatever the clock says
    s.set(0, 0, R15, DEVICES[0], ENCODER).unwrap();
    assert_eq!(s.turn(0, 0, 9 * 1500, (8, false), 0, None), Some(0));
    assert_eq!(s.turn(limits::PARAM_ROWS, 0, 0, (1, false), 0, None), None);
}

/// A block clock reading a long time after the last one this thread took: every knob is at rest again (the settle periods one reading runs are capped at 64, 150 blocks each).
fn later() -> u32 {
    std::thread_local! { static CLOCK: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    CLOCK.with(|c| {
        c.set(c.get() + 70 * 150);
        c.get()
    })
}

/// One emitted step of a row at rest under `encoder`, from `value` (the dead zone first), with `partner` as the bound's other word.
fn step_on(
    s: &mut KnobTurns,
    k: usize,
    encoder: usize,
    value: i32,
    counts: i32,
    partner: Option<i32>,
) -> i32 {
    // the knob has rested since the last turn and swallows the first 8 counts
    let now = later();
    assert_eq!(
        s.turn(k, encoder, now, (8, false), value, partner),
        Some(value)
    );
    s.turn(k, encoder, now, (counts, false), value, partner)
        .unwrap()
}

#[test]
fn the_turn_scale_of_the_page_sets_the_size_of_a_step_and_leaves_the_feel() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set(1, 0, 127 << 8, 2, ENCODER).unwrap();
    assert_eq!(s.own_step(0), 256);
    // the default is one unit; a scale below it changes the size of the step only
    assert_eq!(step_on(&mut s, 0, 0, 0x1234, 3, None), 0x1234 + 256);
    assert!(s.set_scale(0, 16));
    assert_eq!(
        step_on(&mut s, 0, 0, 0x1234, 3, None),
        0x1234 + 16,
        "the low byte is kept"
    );
    assert_eq!(step_on(&mut s, 0, 0, 0x1234, -3, None), 0x1234 - 16);
    assert_eq!(
        step_on(&mut s, 1, 1, 0x1234, 3, None),
        0x1234 + 256,
        "another encoder keeps the default"
    );
    // the same dead zone: 2 counts do not make a step at any scale
    assert_eq!(step_on(&mut s, 0, 0, 0x1234, 2, None), 0x1234);
    // the coarse turn follows the scale (4 normal steps for the coarse step)
    // (a new `set` of the row starts its motion at rest, with no part step left over from the turns above)
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    let now = later();
    assert_eq!(s.turn(0, 0, now, (8, false), 0, None), Some(0));
    assert_eq!(s.turn(0, 0, now, (1, true), 0, None), Some(4 * 16));
    // the own step is the default
    assert!(s.set_scale(0, 256));
    assert_eq!(step_on(&mut s, 0, 0, 0, 3, None), 256);
}

#[test]
fn a_turn_scale_outside_one_to_a_unit_is_refused_and_a_row_never_steps_finer_than_its_own() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set(1, 0, 127 << 8, 2, TUNE).unwrap();
    assert!(!s.set_scale(0, 0));
    assert!(!s.set_scale(0, 257));
    assert!(!s.set_scale(ENCODERS, 16), "an encoder out of the page");
    assert_eq!(
        step_on(&mut s, 0, 0, 0, 3, None),
        256,
        "a refusal changes nothing"
    );
    // the tune row steps one word: a larger scale is its own step
    assert_eq!(s.own_step(1), 1);
    let unscaled = step_on(&mut s, 1, 1, 0, 3, None);
    assert!(s.set_scale(1, 16));
    assert_eq!(step_on(&mut s, 1, 1, 0, 3, None), unscaled);
}

#[test]
fn every_draw_starts_the_scales_over_and_the_next_module_sets_a_row_over() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set(1, 0, 127 << 8, 2, ENCODER).unwrap();
    assert!(s.set_scale(0, 8) && s.set_scale(1, 8));
    // the page draws again, or another page is drawn: the scales are the default until the page sets them
    s.clear_page();
    assert_eq!(step_on(&mut s, 0, 0, 0, 3, None), 256);
    assert_eq!(step_on(&mut s, 1, 1, 0, 3, None), 256);
    // a module that takes the rows next declares its own: no bound of the one before is left
    s.set_bound(0, 1, 16);
    assert_eq!((s.partner(0), s.partner(1)), (Some(1), Some(0)));
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set(1, 0, 127 << 8, 2, ENCODER).unwrap();
    assert_eq!((s.partner(0), s.partner(1)), (None, None));
}

#[test]
fn a_bound_holds_both_rows_one_gap_apart_in_either_direction() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap(); // START
    s.set(1, 0, 127 << 8, 2, ENCODER).unwrap(); // END
    s.set_bound(0, 1, 16);
    // START turned up stops 16 below END, with the low bytes of both
    let end = 0x2005;
    assert_eq!(step_on(&mut s, 0, 0, 0x1ff0, 3, Some(end)), end - 16);
    assert_eq!(
        step_on(&mut s, 0, 0, 0x1000, 3, Some(end)),
        0x1100,
        "below the limit it steps as stock"
    );
    // END turned down stops 16 above START
    let start = 0x1000;
    assert_eq!(
        step_on(&mut s, 1, 0, start + 100, -3, Some(start)),
        start + 16
    );
    assert_eq!(step_on(&mut s, 1, 0, 0x3000, -3, Some(start)), 0x2f00);
    // no partner word known: the stock turn
    assert_eq!(step_on(&mut s, 0, 0, 0x1ff0, 3, None), 0x20f0);
}

#[test]
fn a_word_that_already_breaks_the_bound_only_moves_towards_the_valid_side() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set(1, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set_bound(0, 1, 16);
    // START 0x3000 is past END 0x2000 (saved, p-locked or moved by an LFO): it is not rewritten, and a turn up leaves it
    assert_eq!(step_on(&mut s, 0, 0, 0x3000, 3, Some(0x2000)), 0x3000);
    // a turn down moves it, also while it stays past the limit
    assert_eq!(step_on(&mut s, 0, 0, 0x3000, -3, Some(0x2000)), 0x2f00);
    // a turn that would not move it (no counts) stores the word as it is
    assert_eq!(
        s.turn(0, 0, later(), (0, false), 0x3000, Some(0x2000)),
        Some(0x3000)
    );
    // the same for END below START
    assert_eq!(step_on(&mut s, 1, 0, 0x0800, -3, Some(0x2000)), 0x0800);
    assert_eq!(step_on(&mut s, 1, 0, 0x0800, 3, Some(0x2000)), 0x0900);
}

#[test]
fn the_range_still_clamps_after_the_bound() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set(1, 0, 127 << 8, 2, ENCODER).unwrap();
    s.set_bound(0, 1, 16);
    // END at 0 leaves START no room: the limit is below the range, the range wins
    assert_eq!(step_on(&mut s, 0, 0, 0, 3, Some(0)), 0);
}

#[test]
fn a_turn_scale_and_a_bound_leave_a_row_without_either_as_before() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    assert_eq!(step_on(&mut s, 0, 0, 0, 3, None), 256);
    assert_eq!(
        step_on(&mut s, 0, 0, 0, 3, Some(0)),
        256,
        "a partner word without a bound is not read"
    );
}

#[test]
fn an_encoder_outside_the_page_steps_nothing_so_no_turn_escapes_the_bound() {
    let mut s = KnobTurns::new();
    s.set(0, 0, 127 << 8, 2, ENCODER).unwrap();
    assert_eq!(s.turn(0, ENCODERS, 0, (8, false), 0, None), None);
    assert_eq!(s.turn(0, ENCODERS, 0, (1, false), 0, None), None);
}

/// The list 0, 4, 5, 3 with 1 retired for 4 and 2 for 5, on row 0; rows 1 and 2 depend on it with the defaults 0 and 7 units; row 3 is another parameter.
fn listed() -> KnobTurns {
    let mut s = KnobTurns::new();
    s.set(0, 0, 5 << 8, 1, PLAY).unwrap();
    for k in 1..4 {
        s.set(k, 0, 127 << 8, 1, ENCODER).unwrap();
    }
    assert!(s.set_list(0, Options::new(0x4651, 0x0650)));
    s.set_dependent(1, 0, 0);
    s.set_dependent(2, 0, 7 << 8);
    s
}

#[test]
fn a_list_steps_its_offered_values_and_goes_on_from_a_successor() {
    // (stored value, direction) -> stored value
    let table = [
        (0, 1, 4),
        (4, 1, 5),
        (5, 1, 3),
        (3, 1, 3),
        (3, -1, 5),
        (5, -1, 4),
        (4, -1, 0),
        (0, -1, 0),
        (1, 1, 5),
        (1, -1, 0),
        (2, 1, 3),
        (2, -1, 4),
    ];
    for (from, direction, to) in table {
        let mut s = listed();
        let (from, to) = (from << 8, to << 8);
        // the dead zone, then the counts of one step
        assert_eq!(
            s.turn(0, 0, 0, (8 * direction, false), from, None),
            Some(from)
        );
        let turned = s.turn(0, 0, 0, (6 * direction, false), from, None);
        assert_eq!(turned, Some(to), "from {from} by {direction}");
    }
}

#[test]
fn a_retired_value_wakes_once_and_an_offered_one_never() {
    let s = listed();
    let wake = |listed: i32| {
        let mut writes = std::vec::Vec::new();
        s.wake(0, listed << 8, |k, raw| writes.push((k, raw >> 8)));
        writes
    };
    assert_eq!(wake(1), [(1, 0), (2, 7), (0, 4)]);
    assert_eq!(wake(2), [(1, 0), (2, 7), (0, 5)]);
    // the successor it wrote is offered: the next turn writes nothing more
    for offered in [0, 3, 4, 5] {
        assert!(wake(offered).is_empty(), "{offered}");
    }
}

#[test]
fn a_turn_of_the_list_or_of_a_dependent_wakes_the_list() {
    let s = listed();
    assert_eq!(s.woken_list(0), Some(0));
    assert_eq!(s.woken_list(1), Some(0));
    assert_eq!(s.woken_list(3), None);
}

#[test]
fn a_walk_from_each_retired_value_reaches_every_offered_one_and_comes_back() {
    // offered 0, 6, 7, 3; 1 retired for 6, 2 for 7, 4 and 5 for 3
    let options = Options::new(0x4871, 0x0044_0870);
    for (retired, successor) in [(1, 6), (2, 7), (4, 3), (5, 3)] {
        for directions in [[-1, -1, -1, 1, 1, 1, 1], [1, 1, 1, -1, -1, -1, -1]] {
            let mut s = KnobTurns::new();
            s.set(0, 0, 7 << 8, 1, PLAY).unwrap();
            assert!(s.set_list(0, options));
            let mut value = retired << 8;
            s.wake(0, value, |_, raw| value = raw);
            assert_eq!(value >> 8, successor);
            let offered = [0, 6, 7, 3];
            let mut at = offered.iter().position(|&v| v == successor).unwrap() as i32;
            for direction in directions {
                // each step from a knob at rest: the dead zone, then the counts of one step
                s.motions[0] = KnobMotion::new();
                value = s
                    .turn(0, 0, 0, (8 * direction, false), value, None)
                    .unwrap();
                value = s
                    .turn(0, 0, 0, (6 * direction, false), value, None)
                    .unwrap();
                at = (at + direction).clamp(0, 3);
                assert_eq!(
                    value >> 8,
                    offered[at as usize],
                    "from {retired}: {directions:?} at {direction}"
                );
            }
        }
    }
}

#[test]
fn a_row_given_back_is_no_list_and_frees_its_room() {
    let mut s = listed();
    assert_eq!(s.free_lists(), 3);
    s.forget(0);
    assert_eq!(s.free_lists(), 4);
}
