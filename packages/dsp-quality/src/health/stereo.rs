//! Which output a one-sided input reaches (AES17 channel separation), and how alike the two outputs are.

use super::{Check, Plan, Reading};
use crate::{
    measure::{correlation, db, rms},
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
    let reading = |on: &str, value: String, rank: f64| {
        Reading::new(plan, kind, Check::Stereo, on.into(), value, rank)
    };
    if kind == Kind::Machine {
        let y = render(subject.stimuli()[0], Feed::Both)?;
        let value = match y.as_slice() {
            [left, right] if left != right => {
                format!("stereo, correlation {:.2}", alike(&y).unwrap_or(0.0))
            }
            _ => "mono".into(),
        };
        let inverted = y.len() == 2 && alike(&y).is_some_and(|c| c < -0.5);
        return Ok(vec![
            reading("defaults", value, 0.0).likely_when(inverted, &y, FROM),
        ]);
    }
    let tone = Stimulus::Sine(997.0, -12.0);
    let (left, right) = (render(tone, Feed::Left)?, render(tone, Feed::Right)?);
    let level = |c: &[f32]| rms(&c[FROM..]).max(1e-9);
    // the other side against the fed side
    let to_right = db(level(&left[1]) / level(&left[0]));
    let to_left = db(level(&right[0]) / level(&right[1]));
    let swapped = to_right > 3.0 && to_left > 3.0;
    let mono = render(Stimulus::Chord, Feed::Both)?;
    let c = alike(&mono);
    Ok(vec![
        reading(
            "997 Hz on one input, defaults",
            format!("L to R {to_right:.0} dB, R to L {to_left:.0} dB"),
            to_right.max(to_left),
        )
        .likely_when(swapped, &left, FROM),
        reading(
            "chord on both inputs, defaults",
            c.map_or_else(|| "silent".into(), |c| format!("correlation {c:.2}")),
            -100.0 - c.unwrap_or(1.0),
        )
        .likely_when(c.is_some_and(|c| c < -0.5), &mono, FROM),
    ])
}
