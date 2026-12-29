//! The takes of one module on one device: a stateless expansion over its declared knobs and sounds.

use std::ops::Range;

use super::{
    course::{BLOCK, Course, Motion},
    path::ParameterPath,
    recording::Recording,
    row::{NO_EFFECT_DB, Row, of_channels},
};
use crate::{
    measure::{FLOOR_DB, difference, rms},
    parallel::in_order,
    subject::{Drive, Stimulus, Subject},
};

/// What a run covers.
pub(crate) struct Plan<'a> {
    pub(crate) module: &'a str,
    pub(crate) device: &'a str,
    pub(crate) path: ParameterPath,
    /// One sound and no fast wiggle.
    pub(crate) quick: bool,
    pub(crate) threads: usize,
}

/// A take rendered once more in full, for a picture and for listening.
pub(crate) struct Take {
    pub(crate) recording: Recording,
    pub(crate) values: Vec<f64>,
    pub(crate) still: Vec<Vec<f32>>,
    pub(crate) residuals: Vec<Vec<f32>>,
}

/// Whether the sound must be struck again to keep sounding: a held note lasts a whole take when its level at the end of one is
/// within 20 dB of its level early.
fn dies(subject: &dyn Subject, stimulus: Stimulus) -> Result<bool, String> {
    let blocks = Course::continuous(false).blocks();
    let out = subject.render(
        stimulus,
        &Drive {
            blocks,
            triggers: &[0],
            ..Drive::default()
        },
    )?;
    let at = |from: usize| rms(&out[0][from..from + 9600]);
    Ok(at(blocks * BLOCK - 14_400) < 0.1 * at(4800))
}

/// The render with the knob moving and the one with it left at its start.
fn render(
    subject: &dyn Subject,
    path: ParameterPath,
    knob: usize,
    stimulus: Stimulus,
    again: bool,
    wiggle: bool,
) -> Result<Take, String> {
    let declared = &subject.knobs()[knob];
    let course = if declared.stepped {
        Course::stepped()
    } else {
        Course::continuous(wiggle)
    };
    let set: Vec<f64> = course.positions.iter().map(|&p| declared.at(p)).collect();
    let values = path.dsp_values(subject.kind(), declared, &set);
    let held = vec![values[0]; values.len()];
    let triggers = Course::triggers(course.blocks(), again);
    let render = |values: &[f64]| {
        subject.render(
            stimulus,
            &Drive {
                blocks: course.blocks(),
                moved: Some((knob, values)),
                triggers: &triggers,
                gate: true,
                ..Drive::default()
            },
        )
    };
    let channels = render(&values)?;
    let still = render(&held)?;
    let recording = Recording {
        channels,
        onsets: Course::onsets(&triggers),
        positions: course.positions,
        rests: course.rest,
        motions: course.motions,
    };
    Ok(Take {
        residuals: recording.residuals(),
        recording,
        values,
        still,
    })
}

pub(super) fn rows_of(
    subject: &dyn Subject,
    plan: &Plan,
    knob: usize,
    (stimulus_index, stimulus, again): (usize, Stimulus, bool),
) -> Result<Vec<Row>, String> {
    let take = render(subject, plan.path, knob, stimulus, again, !plan.quick)?;
    let recording = &take.recording;
    let mut kinds: Vec<Motion> = recording.motions.iter().map(|(kind, _)| *kind).collect();
    kinds.dedup();
    Ok(kinds
        .into_iter()
        .map(|kind| {
            let ranges: Vec<Range<usize>> = recording.motion(kind);
            let (faults, channel) = of_channels(&recording.faults(kind, &take.residuals));
            let change_db = recording
                .channels
                .iter()
                .zip(&take.still)
                .map(|(moving, still)| difference(moving, still, &ranges).change_db)
                .fold(FLOOR_DB, f64::max);
            Row {
                module: plan.module.into(),
                device: plan.device.into(),
                knob: subject.knobs()[knob].name.clone(),
                knob_index: knob,
                stepped: subject.knobs()[knob].stepped,
                pitch: subject.knobs()[knob].pitch(),
                stimulus: stimulus.name(),
                stimulus_index,
                struck: again,
                motion: kind.name(),
                kind,
                faults,
                change_db,
                channel,
            }
        })
        .collect())
}

/// All takes of one module on one device.
pub(crate) fn run(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Row>, String> {
    let mut jobs = Vec::new();
    let sounds = subject.stimuli();
    // the quick run takes the last sound: the chord of an effect, the higher note or sample of a machine
    let first = if plan.quick { sounds.len() - 1 } else { 0 };
    for (index, &stimulus) in sounds.iter().enumerate().skip(first) {
        let again = dies(subject, stimulus)?;
        jobs.extend((0..subject.knobs().len()).map(|knob| (knob, (index, stimulus, again))));
    }
    let rows = in_order(plan.threads, &jobs, |&(knob, (index, stimulus, again))| {
        let rows = rows_of(subject, plan, knob, (index, stimulus, again))?;
        // a knob that does nothing to a held note may be read when a note starts
        if !again && rows.iter().all(|row| row.change_db < NO_EFFECT_DB) {
            return rows_of(subject, plan, knob, (index, stimulus, true));
        }
        Ok(rows)
    })?;
    Ok(rows.into_iter().flatten().collect())
}

/// The take of a row again.
pub(crate) fn take(subject: &dyn Subject, plan: &Plan, row: &Row) -> Result<Take, String> {
    let stimulus = subject.stimuli()[row.stimulus_index];
    render(
        subject,
        plan.path,
        row.knob_index,
        stimulus,
        row.struck,
        !plan.quick,
    )
}
