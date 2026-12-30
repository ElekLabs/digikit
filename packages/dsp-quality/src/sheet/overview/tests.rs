use super::knobs;
use crate::{
    health::Check,
    measure::{Fault, MotionFaults},
    motion::{Motion, Row},
};

fn row(pitch: bool, struck: bool) -> Row {
    let quiet = Fault {
        moving_db: -90.0,
        rest_db: -90.0,
    };
    Row {
        module: "m".into(),
        device: "d".into(),
        knob: "k".into(),
        knob_index: 0,
        stepped: false,
        pitch,
        stimulus: "s".into(),
        stimulus_index: 0,
        struck,
        motion: "jump",
        kind: Motion::Jump,
        faults: Some(MotionFaults {
            click: quiet,
            zipper: quiet,
            dip_db: Some(0.0),
        }),
        change_db: Some(0.0),
        refused: None,
        channel: 0,
    }
}

#[test]
fn a_check_that_could_judge_no_row_is_not_none() {
    let rows = [row(true, true)];
    for check in [Check::Click, Check::Zipper, Check::Dropout] {
        assert_eq!(knobs(&rows, check), None);
    }
    let rows = [row(true, true), row(false, false)];
    for check in [Check::Click, Check::Zipper, Check::Dropout] {
        assert_eq!(knobs(&rows, check), Some(("none".into(), false)));
    }
}
