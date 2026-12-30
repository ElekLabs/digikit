//! The exact comparison of a render with motion against the same render with the knob left where it started. It needs a
//! deterministic runner: it says whether the knob changes this sound at all and when the first change arrives.

use std::ops::Range;

use serde::Serialize;

use super::level::{db, rms};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Difference {
    /// The first sample that differs.
    pub first_change: Option<usize>,
    /// RMS of the difference over `motion` against the RMS of the still render there.
    pub change_db: f64,
}

pub fn difference(moving: &[f32], still: &[f32], motion: &[Range<usize>]) -> Difference {
    let part = |x: &[f32]| -> Vec<f32> {
        motion
            .iter()
            .flat_map(|r| x[r.clone()].iter().copied())
            .collect()
    };
    let delta: Vec<f32> = moving.iter().zip(still).map(|(a, b)| a - b).collect();
    let changed = rms(&part(&delta));
    let base = rms(&part(still));
    Difference {
        first_change: delta.iter().position(|&v| v != 0.0),
        change_db: if changed == 0.0 {
            db(0.0)
        } else {
            db(changed / base.max(1e-9))
        },
    }
}
