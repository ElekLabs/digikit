//! The output with no input and no note (AES17 idle channel noise).

use super::{Check, Plan, Reading, settings};
use crate::{
    measure::{db, peak, rms},
    subject::{Drive, Stimulus, Subject},
};

const BLOCKS: usize = 3000;

pub(super) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let kind = subject.kind();
    let stimulus = match kind {
        crate::subject::Kind::Effect => Stimulus::Silence,
        crate::subject::Kind::Machine => subject.stimuli()[0],
    };
    settings(subject, plan)
        .into_iter()
        .map(|(setting, values)| {
            let y = subject.render(
                stimulus,
                &Drive {
                    blocks: BLOCKS,
                    settings: &values,
                    ..Drive::default()
                },
            )?;
            let level = y
                .iter()
                .map(|c| db(rms(&c[c.len() / 2..])))
                .fold(-100.0, f64::max);
            let value = if y.iter().all(|c| peak(c) == 0.0) {
                "zero".into()
            } else {
                format!("{level:.0} dBFS")
            };
            Ok(Reading::new(
                plan,
                kind,
                Check::Idle,
                format!("silence, {setting}"),
                value,
                level,
            )
            .likely_when(level > -80.0, &y, y[0].len() / 2))
        })
        .collect()
}
