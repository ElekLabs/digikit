//! All measurements of one module and its report.

use std::time::Instant;

use super::{BaselineOptions, assemble, conformance, declare, own_cases::OwnCases, stamp};
use crate::{
    QualityModule,
    control::Control,
    health, motion,
    plan::{Case, MoveCase, TestPlan},
    play,
    result::{
        Expectations, Measurement, Report, fault_plot, of_conformance, of_reading, of_row,
        sound_plot,
    },
    subject::{self, Subject},
};

#[cfg(test)]
mod tests;

/// What a measurement was taken from.
enum Source {
    Conformance,
    /// A row of the device with this index.
    Row(usize, motion::Row),
    Reading(health::Reading),
}

fn motion_plan<'a>(
    module: &'a str,
    device: &'a str,
    moves: &'a [MoveCase],
    options: BaselineOptions,
    control: &'a Control,
) -> motion::Plan<'a> {
    motion::Plan {
        module,
        device,
        path: options.path,
        moves,
        threads: options.jobs,
        control,
    }
}

/// The movements that the baseline asks of `module` on `device`: an error without its plan.
fn moves(plans: &[TestPlan], module: &str, device: &str) -> Result<Vec<MoveCase>, String> {
    let plan = plans
        .iter()
        .find(|plan| plan.baseline && plan.module == module && plan.device == device)
        .ok_or_else(|| format!("No baseline plan for {module} on {device}."))?;
    let mut moves = Vec::new();
    for case in &plan.cases {
        match case {
            Case::Move(case) => moves.push(case.clone()),
            Case::Check { .. } => {}
            Case::Play(_) => {
                return Err(
                    "The baseline has a play with fixed values, which gives no level.".into(),
                );
            }
        }
    }
    Ok(moves)
}

pub(super) fn run(
    module: &QualityModule,
    plans: &[TestPlan],
    options: BaselineOptions,
    control: &Control,
) -> Result<Report, String> {
    // a cancel before this module's turn builds nothing
    control.check()?;
    let started = Instant::now();
    let id = module.id().to_string();
    // before the run: a change while it goes on makes the result outdated
    let digest = stamp::of(module, plans)?;
    let devices = declare::devices(module, options.quick);
    let mine = || plans.iter().filter(|plan| plan.module == id);
    let expectations = Expectations::of_plans(mine().filter(|plan| plan.baseline))?;
    let moved: Vec<Vec<MoveCase>> = devices
        .iter()
        .map(|device| moves(plans, &id, device))
        .collect::<Result<_, _>>()?;
    let (mut measurements, mut sources): (Vec<Measurement>, Vec<Source>) = Default::default();
    let mut subjects: Vec<(String, &[MoveCase], Box<dyn Subject>)> = Vec::new();
    let mut not_run = Vec::new();
    // why the first device did not run
    let mut first_failed = String::new();
    if devices.is_empty() {
        not_run.push(format!("{id} supports no device that the rig has."));
    }
    for (device, moved) in devices.iter().zip(&moved) {
        control.check()?;
        for measurement in of_conformance(device, &conformance::run(module, device, control)) {
            measurements.push(measurement);
            sources.push(Source::Conformance);
        }
        control.check()?;
        let measured = subject::load(module, device).and_then(|subject| {
            let rows = motion::run(
                subject.as_ref(),
                &motion_plan(&id, device, moved, options, control),
            )?;
            let plan = health::Plan {
                module: &id,
                device,
                quick: options.quick,
                threads: options.jobs,
                control,
            };
            let readings = health::check(subject.as_ref(), &plan)?;
            Ok((subject, rows, readings))
        });
        control.check()?;
        match measured {
            Ok((subject, rows, readings)) => {
                for row in rows {
                    for measurement in of_row(&row) {
                        measurements.push(measurement);
                        sources.push(Source::Row(subjects.len(), row.clone()));
                    }
                }
                for reading in readings {
                    measurements.push(of_reading(&reading));
                    sources.push(Source::Reading(reading));
                }
                subjects.push((device.clone(), moved, subject));
            }
            Err(error) => {
                let why = format!("{id} on {device}: {error}");
                if Some(device) == devices.first() {
                    first_failed.clone_from(&why);
                }
                not_run.push(why);
            }
        }
    }
    let mut tests = Vec::new();
    if let Some(device) = devices.first() {
        let measured: Vec<Measurement> = measurements
            .iter()
            .filter(|m| &m.device == device)
            .cloned()
            .collect();
        let subject = subjects.iter().find(|(loaded, ..)| loaded == device);
        tests = OwnCases {
            module: &id,
            device,
            subject: subject
                .map(|(_, _, subject)| subject.as_ref())
                .ok_or(first_failed.as_str()),
            measured: &measured,
            play: &|case| play::run(module, device, case).map(|outcome| outcome.judged.result()),
            path: options.path,
            threads: options.jobs,
            control,
        }
        .run(mine())?;
    }
    control.check()?;
    let header = assemble::Header {
        module: id.clone(),
        name: module.name().into(),
        version: module.version().into(),
        digest,
        quick: options.quick,
        path: options.path.label().into(),
        devices: devices.to_vec(),
        seconds: started.elapsed().as_secs_f64(),
        not_run,
        tests,
        measured_on: subjects
            .first()
            .map(|(.., subject)| subject.kind().described()),
    };
    assemble::report(
        header,
        expectations,
        measurements,
        |index, expected| match &sources[index] {
            Source::Conformance => None,
            Source::Reading(reading) => reading.evidence.as_ref().and_then(sound_plot),
            Source::Row(device, row) => {
                let (device, moved, subject) = &subjects[*device];
                motion::take(
                    subject.as_ref(),
                    &motion_plan(&id, device, moved, options, control),
                    row,
                )
                .ok()
                .map(|take| fault_plot(row, expected, &take))
            }
        },
    )
}
