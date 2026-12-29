//! A long run with every knob at its maximum: the output must not keep growing.

use super::{Check, Plan, Reading, settings};
use crate::{
    measure::{db, peak, rms},
    subject::{Drive, Kind, Stimulus, Subject},
};

/// Seconds of the run, full and quick.
const SECONDS: (usize, usize) = (30, 4);
const PER_SECOND: usize = 1500;

pub(super) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let kind = subject.kind();
    let seconds = if plan.quick { SECONDS.1 } else { SECONDS.0 };
    let [_, (setting, values)] = settings(subject);
    let stimulus = match kind {
        Kind::Effect => Stimulus::Noise,
        Kind::Machine => subject.stimuli()[0],
    };
    // a note every 0.25 s; an effect has no triggers
    let triggers: Vec<usize> = (0..seconds * PER_SECOND).step_by(375).collect();
    let y = subject.render(
        stimulus,
        &Drive {
            blocks: seconds * PER_SECOND,
            settings: &values,
            triggers: &triggers,
            gate: true,
            ..Drive::default()
        },
    )?;
    // two windows: from the second second, and at the end
    let two = 48_000 * if plan.quick { 1 } else { 2 };
    let growth = y
        .iter()
        .map(|c| {
            let early = rms(&c[48_000..48_000 + two]);
            let late = rms(&c[c.len() - two..]);
            db(late / early.max(1e-6))
        })
        .fold(-100.0, f64::max);
    let top = y.iter().map(|c| peak(c)).fold(0.0, f64::max);
    let finite = y.iter().flatten().all(|v| v.is_finite());
    let value = if finite {
        format!("{growth:+.1} dB in {seconds} s, peak {:.1} dBFS", db(top))
    } else {
        "not finite".into()
    };
    Ok(vec![
        Reading::new(
            plan,
            kind,
            Check::Stability,
            format!("{}, {setting}", stimulus.name()),
            value,
            if finite { growth } else { f64::MAX },
        )
        .likely_when(!finite || growth > 6.0, &y, y[0].len() - 1),
    ])
}
