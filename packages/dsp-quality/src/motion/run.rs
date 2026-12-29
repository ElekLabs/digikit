//! The takes of one module on one device: a stateless expansion over its declared knobs and sounds, and the measures of each.

use std::ops::Range;

use serde::Serialize;

use super::{
    course::{BLOCK, Course, Motion},
    parallel::in_order,
    stimulus::Stimulus,
    subject::{Drive, Subject},
};
use crate::measure::{
    AtRest, FLOOR_DB, MotionFaults, at_rest, difference, motion_faults, residual, rms, without,
};

/// A change under this level against the still render says that the knob does nothing to this sound.
const NO_EFFECT_DB: f64 = -80.0;
/// What a movement must add before its level counts for the order of the table. It is no limit.
const NEW_DB: f64 = 6.0;
/// A held note lasts a whole take when its level at the end of one is within 20 dB of its level early.

/// One knob, one sound, one motion.
#[derive(Clone, Serialize)]
pub(super) struct Row {
    pub(super) module: String,
    pub(super) device: String,
    pub(super) knob: String,
    #[serde(skip)]
    pub(super) knob_index: usize,
    pub(super) stepped: bool,
    pub(super) stimulus: String,
    #[serde(skip)]
    pub(super) stimulus_index: usize,
    /// The note was struck again every 0.25 s.
    pub(super) struck: bool,
    pub(super) motion: &'static str,
    #[serde(skip)]
    pub(super) kind: Motion,
    pub(super) faults: Option<MotionFaults>,
    /// The exact comparison: how much the motion changes the sound.
    pub(super) change_db: f64,
    pub(super) channel: usize,
}

impl Row {
    /// Why the measures say nothing, when they do not.
    pub(super) fn unjudged(&self) -> Option<&'static str> {
        if self.faults.is_none() {
            Some("silent at rest")
        } else if self.change_db < NO_EFFECT_DB {
            Some("the knob does not change this sound")
        } else {
            None
        }
    }

    /// The level the table is sorted by: that of a click or zipper noise the movement adds.
    pub(super) fn severity(&self) -> f64 {
        let (None, Some(f)) = (self.unjudged(), self.faults) else {
            return FLOOR_DB;
        };
        [f.click, f.zipper]
            .into_iter()
            .filter(|fault| fault.excess_db() >= NEW_DB)
            .map(|fault| fault.moving_db)
            .fold(FLOOR_DB, f64::max)
    }
}

#[derive(Clone, Serialize)]
pub(super) struct RestRow {
    pub(super) module: String,
    pub(super) device: String,
    pub(super) stimulus: String,
    pub(super) held: bool,
    pub(super) rest: AtRest,
}

/// A take rendered once more in full, for a picture and for listening.
pub(super) struct Take {
    pub(super) course: Course,
    pub(super) values: Vec<f64>,
    pub(super) onsets: Vec<Range<usize>>,
    pub(super) moving: Vec<f32>,
    pub(super) still: Vec<f32>,
    pub(super) residual: Vec<f32>,
}

/// Whether the sound must be struck again to keep sounding.
fn dies(subject: &dyn Subject, stimulus: Stimulus) -> Result<bool, String> {
    let blocks = Course::continuous().blocks();
    let out = subject.render(
        stimulus,
        &Drive {
            blocks,
            moved: None,
            triggers: &[0],
            end: None,
        },
    )?;
    let at = |from: usize| rms(&out[0][from..from + 9600]);
    Ok(at(blocks * BLOCK - 14_400) < 0.1 * at(4800))
}

fn course_of(stepped: bool) -> Course {
    if stepped {
        Course::stepped()
    } else {
        Course::continuous()
    }
}

/// The render with the knob moving and the one with it left at its start.
struct Renders {
    course: Course,
    values: Vec<f64>,
    triggers: Vec<usize>,
    moving: Vec<Vec<f32>>,
    still: Vec<Vec<f32>>,
}

fn renders(
    subject: &dyn Subject,
    knob: usize,
    stimulus: Stimulus,
    again: bool,
) -> Result<Renders, String> {
    let declared = &subject.knobs()[knob];
    let course = course_of(declared.stepped);
    let values: Vec<f64> = course.positions.iter().map(|&p| declared.at(p)).collect();
    let held = vec![values[0]; values.len()];
    let triggers = Course::triggers(course.blocks(), again);
    let render = |values: &[f64]| {
        subject.render(
            stimulus,
            &Drive {
                blocks: course.blocks(),
                moved: Some((knob, values)),
                triggers: &triggers,
                end: None,
            },
        )
    };
    let (moving, still) = (render(&values)?, render(&held)?);
    Ok(Renders {
        course,
        values,
        triggers,
        moving,
        still,
    })
}

fn rows_of(
    subject: &dyn Subject,
    module: &str,
    device: &str,
    knob: usize,
    (stimulus_index, stimulus, again): (usize, Stimulus, bool),
) -> Result<Vec<Row>, String> {
    let Renders {
        course,
        triggers,
        moving,
        still,
        ..
    } = renders(subject, knob, stimulus, again)?;
    let onsets = Course::onsets(&triggers);
    let rest = without(&course.rest, &onsets);
    let residuals: Vec<Vec<f32>> = moving.iter().map(|x| residual(x)).collect();
    let mut kinds: Vec<Motion> = course.motions.iter().map(|(kind, _)| *kind).collect();
    kinds.dedup();
    Ok(kinds
        .into_iter()
        .map(|kind| {
            let ranges: Vec<Range<usize>> = course
                .motions
                .iter()
                .filter(|(k, _)| *k == kind)
                .map(|(_, range)| range.clone())
                .collect();
            let ranges = without(&ranges, &onsets);
            let mut row = Row {
                module: module.into(),
                device: device.into(),
                knob: subject.knobs()[knob].name.clone(),
                knob_index: knob,
                stepped: subject.knobs()[knob].stepped,
                stimulus: stimulus.name(),
                stimulus_index,
                struck: again,
                motion: kind.name(),
                kind,
                faults: None,
                change_db: FLOOR_DB,
                channel: 0,
            };
            // the worst channel speaks for the take
            for (channel, signal) in moving.iter().enumerate() {
                let faults = motion_faults(signal, &residuals[channel], &rest, &ranges);
                let changed = difference(signal, &still[channel], &ranges).change_db;
                row.change_db = row.change_db.max(changed);
                let level = |f: &Option<MotionFaults>| f.map_or(f64::MIN, |f| f.click.moving_db);
                if level(&faults) > level(&row.faults) {
                    row.faults = faults;
                    row.channel = channel;
                }
            }
            row
        })
        .collect())
}

/// All takes of one module on one device.
pub(super) fn run(
    subject: &dyn Subject,
    module: &str,
    device: &str,
    threads: usize,
) -> Result<(Vec<Row>, Vec<RestRow>), String> {
    let (mut jobs, mut resting) = (Vec::new(), Vec::new());
    for (index, &stimulus) in subject.stimuli().iter().enumerate() {
        let again = dies(subject, stimulus)?;
        // 1 s with the input, 1.5 s after it, at the defaults
        let out = subject.render(
            stimulus,
            &Drive {
                blocks: 3750,
                moved: None,
                triggers: &Course::triggers(1500, again),
                end: Some(1500),
            },
        )?;
        let split = 1500 * BLOCK;
        let worst = out
            .iter()
            .map(|x| at_rest(&x[..split], &x[split..]))
            .max_by(|a, b| a.tail_dbfs.total_cmp(&b.tail_dbfs))
            .ok_or("a render has no channel")?;
        resting.push(RestRow {
            module: module.into(),
            device: device.into(),
            stimulus: stimulus.name(),
            held: !again,
            rest: worst,
        });
        jobs.extend((0..subject.knobs().len()).map(|knob| (knob, (index, stimulus, again))));
    }
    let rows = in_order(threads, &jobs, |&(knob, (index, stimulus, again))| {
        let rows = rows_of(subject, module, device, knob, (index, stimulus, again))?;
        // a knob that does nothing to a held note may be read when a note starts
        if !again && rows.iter().all(|row| row.change_db < NO_EFFECT_DB) {
            return rows_of(subject, module, device, knob, (index, stimulus, true));
        }
        Ok(rows)
    })?;
    Ok((rows.into_iter().flatten().collect(), resting))
}

/// The take of a row again.
pub(super) fn take(subject: &dyn Subject, row: &Row) -> Result<Take, String> {
    let stimulus = subject.stimuli()[row.stimulus_index];
    let Renders {
        course,
        values,
        triggers,
        moving,
        still,
    } = renders(subject, row.knob_index, stimulus, row.struck)?;
    let pick = |mut channels: Vec<Vec<f32>>| channels.swap_remove(row.channel);
    let (moving, still) = (pick(moving), pick(still));
    Ok(Take {
        residual: residual(&moving),
        onsets: Course::onsets(&triggers),
        course,
        values,
        moving,
        still,
    })
}
