//! All measures of one module, and the examples of its likely faults.

use std::{path::Path, time::Instant};

use super::{BaselineOptions, example};
use crate::{
    QualityModule, health, motion,
    subject::{self, Subject},
};

/// Examples of knob faults of one module.
const KNOB_EXAMPLES: usize = 6;

pub(super) struct ModuleRun {
    pub(super) id: String,
    pub(super) seconds: f64,
    pub(super) rows: Vec<motion::Row>,
    pub(super) readings: Vec<health::Reading>,
    /// The likely faults, each with its picture and players.
    pub(super) findings: Vec<String>,
    pub(super) failed: Vec<String>,
}

pub(super) fn run(module: &QualityModule, out: &Path, options: BaselineOptions) -> ModuleRun {
    let started = Instant::now();
    let id = module.id().to_string();
    let (mut rows, mut readings, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    let mut subjects: Vec<(String, Box<dyn Subject>)> = Vec::new();
    let devices = module.devices().len();
    for device in &module.devices()[..if options.quick {
        devices.min(1)
    } else {
        devices
    }] {
        let measured = subject::load(module, device).and_then(|subject| {
            let plan = motion::Plan {
                module: &id,
                device,
                path: options.path,
                quick: options.quick,
                threads: options.jobs,
            };
            let rows = motion::run(subject.as_ref(), &plan)?;
            let plan = health::Plan {
                module: &id,
                device,
                quick: options.quick,
                threads: options.jobs,
            };
            let readings = health::check(subject.as_ref(), &plan)?;
            Ok((subject, rows, readings))
        });
        match measured {
            Ok((subject, r, q)) => {
                rows.extend(r);
                readings.extend(q);
                subjects.push((device.clone(), subject));
            }
            Err(error) => failed.push(format!("{id} on {device}: {error}")),
        }
    }
    let mut findings = Vec::new();
    for (index, row) in motion::examples(&rows, KNOB_EXAMPLES)
        .into_iter()
        .enumerate()
    {
        let found = subjects
            .iter()
            .find(|(device, _)| *device == row.device)
            .ok_or_else(|| "a row without its rig".to_string())
            .and_then(|(device, subject)| {
                let plan = motion::Plan {
                    module: &id,
                    device,
                    path: options.path,
                    quick: options.quick,
                    threads: options.jobs,
                };
                motion::take(subject.as_ref(), &plan, row)
            })
            .and_then(|take| example::knob(out, index, row, options.path.label(), &take));
        match found {
            Ok(finding) => findings.push(finding),
            Err(error) => failed.push(format!("{id}: picture of {}: {error}", row.knob)),
        }
    }
    let mut likely: Vec<&health::Reading> = readings.iter().filter(|r| r.likely).collect();
    likely.sort_by(|a, b| a.check.cmp(&b.check).then(b.rank.total_cmp(&a.rank)));
    likely.dedup_by_key(|r| r.check);
    findings.extend(likely.into_iter().filter_map(example::reading));
    ModuleRun {
        seconds: started.elapsed().as_secs_f64(),
        id,
        rows,
        readings,
        findings,
        failed,
    }
}
