use super::{super::super::course::Motion, Noise, Row, excluded, worst};
use crate::measure::{Fault, MotionFaults};

fn row(moving_db: f64, rest_db: f64) -> Row {
    let click = Fault { moving_db, rest_db };
    Row {
        module: "m".into(),
        device: "d".into(),
        knob: "k".into(),
        knob_index: 0,
        case_index: 0,
        stepped: false,
        pitch: false,
        stimulus: "s".into(),
        stimulus_index: 0,
        struck: false,
        motion: "jump",
        kind: Motion::Jump,
        faults: Some(MotionFaults {
            click,
            zipper: Fault {
                moving_db: -100.0,
                rest_db: -100.0,
            },
            dip_db: Some(0.0),
        }),
        change_db: None,
        refused: None,
        channel: 0,
    }
}

#[test]
fn the_worst_is_the_highest_added_level_of_the_rows_that_count() {
    let mut pitch = row(-5.0, -90.0);
    pitch.pitch = true;
    let mut refused = row(-6.0, -90.0);
    refused.refused = Some("the note ended");
    let declared = row(-7.0, -90.0);
    let hidden = row(-1.0, -10.0);
    // louder than the answer, but it rests as loud as it moves
    let not_added = row(-25.0, -26.0);
    let counted = row(-40.0, -90.0);
    let rows = [pitch, refused, declared, hidden, not_added, counted];
    let adds = |i: usize| (i == 2).then_some("new echoes");
    let listed = rows.iter().enumerate().map(|(i, r)| (r, adds(i)));
    assert_eq!(worst(listed, Noise::Click), Some((5, -40.0)));
    let why: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| excluded(r, adds(i), Noise::Click))
        .collect();
    assert_eq!(
        why,
        [
            Some("pitch knob"),
            Some("the note ended"),
            Some("new echoes"),
            Some("the resting sound hides it"),
            None,
            None
        ]
    );
}
