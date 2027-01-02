//! The takes of one module on one device: a stateless expansion over its declared knobs and sounds.

use std::ops::Range;

use super::{
    course::{BLOCK, Course, Motion},
    path::ParameterPath,
    recording::Recording,
    row::{NO_EFFECT_DB, Row, of_channels},
};
use crate::{
    control::Control,
    measure::{FLOOR_DB, difference, rms},
    parallel::in_order,
    plan::MoveCase,
    subject::{Drive, Kind, Stimulus, Subject},
};

/// What a run covers.
pub(crate) struct Plan<'a> {
    pub(crate) module: &'a str,
    pub(crate) device: &'a str,
    pub(crate) path: ParameterPath,
    /// The movements of the plans: their sounds and courses.
    pub(crate) moves: &'a [MoveCase],
    pub(crate) threads: usize,
    pub(crate) control: &'a Control,
}

/// A take rendered once more in full, for a picture and for listening.
pub(crate) struct Take {
    pub(crate) recording: Recording,
    pub(crate) still: Vec<Vec<f32>>,
    /// The input of an effect; a machine has none.
    pub(crate) input: Option<Vec<f32>>,
    pub(crate) residuals: Vec<Vec<f32>>,
}

/// How long a held note must last to count as one that keeps sounding: 5.75 s.
const HELD_BLOCKS: usize = 8625;

/// The fixed values of a case as the subject takes them: a plan states knob values, as a test file writes them.
fn words(subject: &dyn Subject, values: &[f64]) -> Vec<f64> {
    values
        .iter()
        .zip(subject.knobs())
        .map(|(value, knob)| value * knob.unit)
        .collect()
}

/// Whether the sound must be struck again to keep sounding: a held note lasts a whole take when its level at the end of one is
/// within 20 dB of its level early.
fn dies(subject: &dyn Subject, stimulus: Stimulus, settings: &[f64]) -> Result<bool, String> {
    let blocks = HELD_BLOCKS;
    let out = subject.render(
        stimulus,
        &Drive {
            blocks,
            settings,
            triggers: &[0],
            ..Drive::default()
        },
    )?;
    let at = |from: usize| rms(&out[0][from..from + 9600]);
    Ok(at(blocks * BLOCK - 14_400) < 0.1 * at(4800))
}

/// The knob of the subject that a case moves.
fn knob_of(subject: &dyn Subject, case: &MoveCase) -> Result<usize, String> {
    subject
        .knobs()
        .iter()
        .position(|knob| knob.name == case.parameter)
        .ok_or_else(|| format!("The plan moves {}, which is no knob.", case.parameter))
}

/// One take: a knob, a sound of its case, and whether the note is struck again.
#[derive(Clone, Copy)]
pub(crate) struct Job<'a> {
    knob: usize,
    case: &'a MoveCase,
    case_index: usize,
    sound: usize,
    again: bool,
}

/// The render with the knob moving and the one with it left at its start.
fn render(subject: &dyn Subject, path: ParameterPath, job: Job) -> Result<Take, String> {
    let declared = &subject.knobs()[job.knob];
    let stimulus = Stimulus::from(job.case.play[job.sound]);
    let course = Course::of(&job.case.course)?;
    let set: Vec<f64> = course.positions.iter().map(|&p| declared.at(p)).collect();
    let values = path.dsp_values(subject.kind(), declared, &set);
    let held = vec![values[0]; values.len()];
    let triggers = Course::triggers(course.blocks(), job.again.then_some(job.case.retrigger));
    let settings = words(subject, &job.case.values);
    let render = |values: &[f64]| {
        subject.render(
            stimulus,
            &Drive {
                blocks: course.blocks(),
                settings: &settings,
                moved: Some((job.knob, values)),
                triggers: &triggers,
                gate: true,
                ..Drive::default()
            },
        )
    };
    let channels = render(&values)?;
    let still = render(&held)?;
    let input = (subject.kind() == Kind::Effect).then(|| {
        (0..course.blocks() * BLOCK)
            .map(|n| stimulus.input(n))
            .collect()
    });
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
        still,
        input,
    })
}

fn rows_of(subject: &dyn Subject, plan: &Plan, job: Job) -> Result<Vec<Row>, String> {
    let take = render(subject, plan.path, job)?;
    let knob_declared = &subject.knobs()[job.knob];
    let mut rows = rows(
        &take,
        plan.device,
        &knob_declared.name,
        &Source {
            module: plan.module,
            stimulus: Stimulus::from(job.case.play[job.sound]).name(),
            pitch: knob_declared.pitch(),
            struck: job.again,
        },
    );
    for row in &mut rows {
        row.knob_index = job.knob;
        row.case_index = job.case_index;
        row.stepped = knob_declared.stepped;
        row.stimulus_index = job.sound;
    }
    Ok(rows)
}

/// What a take is of, beside its knob.
pub(crate) struct Source<'a> {
    pub(crate) module: &'a str,
    pub(crate) stimulus: String,
    pub(crate) pitch: bool,
    /// The note was struck again during the take.
    pub(crate) struck: bool,
}

/// One row for each kind of motion of a take.
pub(crate) fn rows(take: &Take, device: &str, knob: &str, source: &Source) -> Vec<Row> {
    let recording = &take.recording;
    let mut kinds: Vec<Motion> = recording.motions.iter().map(|(kind, _)| *kind).collect();
    kinds.dedup();
    kinds
        .into_iter()
        .map(|kind| {
            let ranges: Vec<Range<usize>> = recording.motion(kind);
            let (faults, channel) = of_channels(&recording.faults(kind, &take.residuals));
            let change_db = (!take.still.is_empty()).then(|| {
                recording
                    .channels
                    .iter()
                    .zip(&take.still)
                    .map(|(moving, still)| difference(moving, still, &ranges).change_db)
                    .fold(FLOOR_DB, f64::max)
            });
            Row {
                module: source.module.into(),
                device: device.into(),
                knob: knob.into(),
                knob_index: 0,
                case_index: 0,
                stepped: false,
                pitch: source.pitch,
                stimulus: source.stimulus.clone(),
                stimulus_index: 0,
                struck: source.struck,
                motion: kind.name(),
                kind,
                faults,
                change_db,
                refused: None,
                channel,
            }
        })
        .collect()
}

/// All takes of one module on one device: the first sound of every case, then the second.
pub(crate) fn run(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Row>, String> {
    let mut jobs = Vec::new();
    let sounds = plan.moves.iter().map(|case| case.play.len()).max();
    // by sound and fixed values
    let mut dying: Vec<(String, &[f64], bool)> = Vec::new();
    for sound in 0..sounds.unwrap_or(0) {
        plan.control.check()?;
        for (case_index, case) in plan.moves.iter().enumerate() {
            let Some(&played) = case.play.get(sound) else {
                continue;
            };
            let stimulus = Stimulus::from(played);
            let name = stimulus.name();
            let known = dying
                .iter()
                .find(|(known, values, _)| *known == name && *values == case.values);
            let again = match known {
                Some(&(_, _, again)) => again,
                None => {
                    let again = dies(subject, stimulus, &words(subject, &case.values))?;
                    dying.push((name, &case.values, again));
                    again
                }
            };
            jobs.push(Job {
                knob: knob_of(subject, case)?,
                case,
                case_index,
                sound,
                again,
            });
        }
    }
    let steps = plan
        .control
        .stage(plan.module, plan.device, "Knobs", jobs.len());
    let rows = in_order(plan.threads, &jobs, |&job| {
        steps.check()?;
        let rows = rows_of(subject, plan, job)?;
        steps.finished_one();
        // a knob that does nothing to a held note may be read when a note starts
        if !job.again
            && rows
                .iter()
                .all(|row| row.change_db.is_some_and(|db| db < NO_EFFECT_DB))
        {
            return rows_of(subject, plan, Job { again: true, ..job });
        }
        Ok(rows)
    })?;
    Ok(rows.into_iter().flatten().collect())
}

/// The take of a row again.
pub(crate) fn take(subject: &dyn Subject, plan: &Plan, row: &Row) -> Result<Take, String> {
    let case = plan
        .moves
        .get(row.case_index)
        .ok_or("the row has no case")?;
    render(
        subject,
        plan.path,
        Job {
            knob: row.knob_index,
            case,
            case_index: row.case_index,
            sound: row.stimulus_index,
            again: row.struck,
        },
    )
}
