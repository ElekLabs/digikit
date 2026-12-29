//! A machine struck again while it sounds, on the same note and on another one: the jump in the output at the strike, against the
//! jumps of the sound itself and of its start from silence.

use super::{Check, Plan, Reading};
use crate::{
    measure::{db, peak, step},
    subject::{Drive, Stimulus, Subject},
};

const BLOCKS: usize = 1500;
/// The samples after a strike in which the cut of the old sound falls.
const AFTER: usize = 96;

pub(super) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let stimulus = subject.stimuli()[0];
    let note = match stimulus {
        Stimulus::Note(note) => note,
        _ => 60,
    };
    let cases = [
        (Check::Retrigger, "same note every 83 ms", vec![], 125),
        (Check::Retrigger, "same note every 8 ms", vec![], 12),
        (
            Check::Steal,
            "two notes in turn every 83 ms",
            vec![note, note + 7],
            125,
        ),
    ];
    cases
        .into_iter()
        .map(|(check, what, notes, every)| {
            let triggers: Vec<usize> = (0..BLOCKS).step_by(every).collect();
            let y = subject.render(
                stimulus,
                &Drive {
                    blocks: BLOCKS,
                    triggers: &triggers,
                    notes: &notes,
                    ..Drive::default()
                },
            )?;
            // one strike alone shows the start from silence and the sound that follows
            let alone = subject.render(
                stimulus,
                &Drive {
                    blocks: BLOCKS,
                    triggers: &[0],
                    ..Drive::default()
                },
            )?;
            let own = step(&alone[0], 0..alone[0].len()).max(1e-6);
            let (cut, at) = triggers[1..]
                .iter()
                .map(|&k| (step(&y[0], k * 32..k * 32 + AFTER), k * 32))
                .fold(
                    (0.0, 0),
                    |top, found| if found.0 > top.0 { found } else { top },
                );
            let over = db(cut.max(1e-6) / own);
            Ok(Reading::new(
                plan,
                subject.kind(),
                check,
                format!("{}, {what}", stimulus.name()),
                format!(
                    "step {:.0} % of peak, {over:+.0} dB",
                    100.0 * cut / peak(&alone[0]).max(1e-6)
                ),
                over,
            )
            .likely_when(over > 6.0 && cut > 0.05, &y, at))
        })
        .collect()
}
