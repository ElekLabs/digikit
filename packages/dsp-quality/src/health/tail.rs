//! How long the output lasts after the input stops or the note is released.

use super::{Check, Plan, Reading, settings};
use crate::{
    measure::tail_end,
    result::State,
    subject::{Drive, Kind, Stimulus, Subject},
};

const END: usize = 1500;
const BLOCKS: usize = 9000;
const FLOOR_DBFS: f64 = -90.0;
/// The value of an output that never ends.
const ENDLESS: f64 = 1e9;

pub(super) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let kind = subject.kind();
    let stimulus = match kind {
        Kind::Effect => Stimulus::Chord,
        Kind::Machine => subject.stimuli()[0],
    };
    let mut out = Vec::new();
    for (setting, values) in settings(subject, plan) {
        let y = subject.render(
            stimulus,
            &Drive {
                blocks: BLOCKS,
                settings: &values,
                triggers: &[0],
                end: Some(END),
                ..Drive::default()
            },
        )?;
        let after: Vec<Option<usize>> = y
            .iter()
            .map(|c| tail_end(&c[END * 32..], FLOOR_DBFS))
            .collect();
        let longest = after.iter().try_fold(0, |top, end| end.map(|e| top.max(e)));
        let seconds = longest.map(|n| n as f64 / 48_000.0);
        let value = seconds.map_or_else(|| "over 5 s".into(), |s| format!("{s:.2} s"));
        // a long tail may be what every knob at its maximum asks for; a machine is closed by the stock amp envelope
        let state = if values.is_empty() && kind == Kind::Effect {
            State::Measured
        } else {
            State::NotApplicable
        };
        out.push(
            Reading::new(
                plan,
                Check::Tail,
                format!("{}, {setting}", stimulus.name()),
                value,
                seconds.unwrap_or(ENDLESS),
            )
            .state(state)
            .heard_at(&y, END * 32),
        );
    }
    Ok(out)
}
