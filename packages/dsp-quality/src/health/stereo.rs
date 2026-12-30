//! Which output a one-sided input reaches (channel separation), and how alike the two outputs are.

use super::{Check, Plan, Reading};
use crate::{
    measure::{correlation, db, rms},
    result::State,
    subject::{Drive, Feed, Kind, Stimulus, Subject},
};

const BLOCKS: usize = 1500;
/// Clear of the onset.
const FROM: usize = 12_000;

pub(super) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let kind = subject.kind();
    let render = |stimulus, feed| {
        subject.render(
            stimulus,
            &Drive {
                blocks: BLOCKS,
                triggers: &[0],
                feed,
                ..Drive::default()
            },
        )
    };
    let alike = |y: &[Vec<f32>]| correlation(&y[0][FROM..], &y[1][FROM..]);
    let reading = |check, on: &str, value: String, rank: f64| {
        Reading::new(plan, check, on.into(), value, rank)
    };
    // the correlation of the two outputs; a silent one has none
    let correlation_of = |on: &str, y: &[Vec<f32>]| match alike(y) {
        Some(c) => reading(Check::Correlation, on, format!("{c:.2}"), c),
        None => reading(Check::Correlation, on, "silent".into(), 0.0).state(State::NotMeasured),
    };
    if kind == Kind::Machine {
        let y = render(subject.stimuli()[0], Feed::Both)?;
        let found = match y.as_slice() {
            [left, right] if left != right => correlation_of("defaults", &y),
            // one signal on both sides
            _ => reading(Check::Correlation, "defaults", "mono".into(), 1.0),
        };
        return Ok(vec![found.heard_at(&y, FROM)]);
    }
    let tone = Stimulus::Sine(997.0, -12.0);
    let (left, right) = (render(tone, Feed::Left)?, render(tone, Feed::Right)?);
    let level = |c: &[f32]| rms(&c[FROM..]).max(1e-9);
    // the other side against the fed side
    let to_right = db(level(&left[1]) / level(&left[0]));
    let to_left = db(level(&right[0]) / level(&right[1]));
    let mono = render(Stimulus::Chord, Feed::Both)?;
    Ok(vec![
        // swapped when both sides cross, so the smaller crossfeed counts
        reading(
            Check::Stereo,
            "997 Hz on one input, defaults",
            format!("L to R {to_right:.0} dB, R to L {to_left:.0} dB"),
            to_right.min(to_left),
        )
        .heard_at(&left, FROM),
        correlation_of("chord on both inputs, defaults", &mono).heard_at(&mono, FROM),
    ])
}
