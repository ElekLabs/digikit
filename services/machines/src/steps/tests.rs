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
fn run<const N: usize>(s: &mut Steps, k: usize, events: [i32; N]) -> [i32; N] {
    assert_eq!(s.turn(k, 0, 8, false, 0), Some(0));
    let mut value = 0;
    let mut moved = [0; N];
    for (m, c) in moved.iter_mut().zip(events) {
        let next = s.turn(k, 0, c, false, value).unwrap();
        *m = next - value;
        value = next;
    }
    moved
}

#[test]
fn a_continuous_role_steps_by_class_b_a_stepped_role_by_class_d() {
    // finding 201: B is 3 counts a step with no lockout, D 6 counts a step with the lockout; a step is a unit, 256 words
    for d in DEVICES {
        let mut b = Steps::new();
        b.set(0, 0, 127 << 8, d, ENCODER).unwrap();
        assert_eq!(run(&mut b, 0, [3, 3, 3]), [256, 256, 256], "device {d}");
        let mut st = Steps::new();
        st.set(0, 0, 127 << 8, d, ONOFF).unwrap();
        assert_eq!(run(&mut st, 0, [3, 3, 6]), [0, 256, 0], "device {d}");
    }
}

#[test]
fn the_stepped_roles_step_alike_on_every_device() {
    // the device with id 3 has no stock stepped row for these (its copies are class B rows), the role still steps like a D row: 6 counts a step, the lockout after it
    for d in DEVICES {
        for role in [ONOFF, PLAY] {
            let mut s = Steps::new();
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
        let mut s = Steps::new();
        s.set(0, 0, R15, d, SLOT).unwrap();
        assert_eq!(
            s.turn(0, 0, 8, false, 0),
            Some(0),
            "the dead zone of a knob at rest"
        );
        let mut value = 0;
        let mut moved = [0; 6];
        for m in moved.iter_mut() {
            let next = s.turn(0, 0, 4, false, value).unwrap();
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
        let mut slot = Steps::new();
        slot.set(0, 0, R15, d, SLOT).unwrap();
        assert_eq!(run(&mut slot, 0, [4]), [256], "device {d}");
        let mut tune = Steps::new();
        tune.set(0, 0, 124 << 8, d, TUNE).unwrap();
        // a step a count, 1 raw word (the normal part has no x256)
        assert_eq!(run(&mut tune, 0, [1]), [1], "device {d}");
        // a coarse event counts 3 (12 on the device with id 3) times and steps whole units (x256): 1 step, 4 on the device with id 3
        let mut coarse = Steps::new();
        coarse.set(0, 0, 124 << 8, d, TUNE).unwrap();
        assert_eq!(coarse.turn(0, 0, 8, false, 0), Some(0));
        let steps = if d == 3 { 4 } else { 1 };
        assert_eq!(
            coarse.turn(0, 0, 1, true, 0),
            Some(steps * 256),
            "device {d}"
        );
    }
}

#[test]
fn a_device_or_role_without_feel_data_fails_and_leaves_the_row_as_it_was() {
    let mut s = Steps::new();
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
    let mut s = Steps::new();
    s.set(0, 0, R15, DEVICES[0], ENCODER).unwrap();
    // 8 counts at the dead zone of a knob at rest: swallowed, the bucket drains from 48 to 24
    assert_eq!(s.turn(0, 0, 8, false, 0), Some(0));
    assert_eq!(s.turn(0, 0, 3, false, 0), Some(256));
    // the same turn 5 s later finds the knob at rest again (no tick between): the dead zone swallows again
    assert_eq!(s.turn(0, 5 * 1500, 8, false, 0), Some(0));
    // a new `set` starts a motion at rest whatever the clock says
    s.set(0, 0, R15, DEVICES[0], ENCODER).unwrap();
    assert_eq!(s.turn(0, 9 * 1500, 8, false, 0), Some(0));
    assert_eq!(s.turn(limits::PARAM_ROWS, 0, 1, false, 0), None);
}
