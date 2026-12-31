use std::path::Path;

use serde_json::{Value, json};

use super::super::{Check, Heard, Trace};

fn heard(trace: &Trace, spec: Value) -> bool {
    let check: Check = serde_json::from_value(spec.clone()).unwrap();
    let heard = Heard {
        case: "",
        module: "",
        device: "",
        trace,
        dir: Path::new(""),
    };
    check.evaluate(&heard, spec)["ok"] == true
}

/// A block of a square wave of 48 samples in the left channel.
fn square(block: usize) -> [f32; 64] {
    std::array::from_fn(|i| {
        if ((block * 32 + i) / 24).is_multiple_of(2) {
            0.5
        } else {
            -0.5
        }
    })
}

/// A voice that reads 32 frames a block, publishes where it reads and ends in block 3.
fn voice() -> Trace {
    let frame = |block: usize| (block as u32 + 1) * 32;
    Trace {
        output: (0..4).map(square).collect(),
        cursor: (0..4).map(|k| vec![None, None, Some(frame(k))]).collect(),
        playhead: (0..4)
            .map(|k| {
                if k < 3 {
                    1 << 31 | 5 << 25 | frame(k)
                } else {
                    0
                }
            })
            .collect(),
        active: vec![1, 1, 1, 0],
        ..Trace::default()
    }
}

#[test]
fn a_voice_ends_in_its_window_and_reads_the_frame_it_publishes() {
    let trace = voice();
    let ends = |after, within| json!({"kind": "voice-ends", "after": after, "within": within});
    assert!(heard(&trace, ends(0, 3)));
    assert!(!heard(&trace, ends(0, 2)));
    assert!(!heard(&trace, ends(3, 4)));
    let read = |equals| json!({"kind": "cursor", "index": 2, "equals": equals, "blocks": [1, 2]});
    assert!(heard(&trace, read(64)));
    assert!(!heard(&trace, read(65)));
    let shows = |is: &str, slot, first, end| json!({"kind": "playhead", "is": is, "slot": slot, "blocks": [first, end]});
    assert!(heard(&trace, shows("reading", 5, 0, 3)));
    assert!(!heard(&trace, shows("reading", 4, 0, 3)));
    assert!(!heard(&trace, shows("reading", 5, 0, 4)));
    assert!(heard(&trace, shows("off", 0, 3, 4)));
    assert!(!heard(&trace, shows("off", 0, 2, 4)));
}

#[test]
fn a_level_a_pitch_and_a_repeat_are_of_the_window() {
    // a square of 48 samples: 1000 Hz at 0.5 in peak and RMS
    let trace = voice();
    assert!(heard(
        &trace,
        json!({"kind": "level", "amp": 0.5, "tol": 0.001})
    ));
    assert!(!heard(
        &trace,
        json!({"kind": "level", "amp": 0.4, "tol": 0.001})
    ));
    let pitch = |hz: f64| json!({"kind": "pitch-hz", "expect": hz, "cents": 1});
    // a pitch needs more periods than the voice's four blocks hold
    let long = Trace {
        output: (0..16).map(square).collect(),
        ..Trace::default()
    };
    assert!(heard(&long, pitch(1000.0)));
    assert!(!heard(&long, pitch(1001.0)));
    // the square comes round every 3 blocks of 32 samples
    let blocks =
        |kind: &str, other| json!({"kind": kind, "blocks": [3, 4], "other": [other, other + 1]});
    assert!(heard(&trace, blocks("repeats", 0)));
    assert!(!heard(&trace, blocks("repeats", 1)));
    assert!(heard(&trace, blocks("differs", 1)));
    assert!(!heard(&trace, blocks("differs", 0)));
}
