//! All measurements of one module and its report.

use std::time::Instant;

use super::{BaselineOptions, assemble, conformance, stamp};
use crate::{
    QualityModule,
    control::Control,
    health, motion,
    result::{
        Measurement, Report, fault_plot, of_conformance, of_reading, of_row, sound_plot,
    },
    subject::{self, Subject},
};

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
    options: BaselineOptions,
    control: &'a Control,
) -> motion::Plan<'a> {
    motion::Plan {
        module,
        device,
        path: options.path,
        quick: options.quick,
        threads: options.jobs,
        control,
    }
}

pub(super) fn run(
    module: &QualityModule,
    options: BaselineOptions,
    control: &Control,
) -> Result<Report, String> {
    let started = Instant::now();
    let id = module.id().to_string();
    // before the run: a change while it goes on makes the result outdated
    let digest = stamp::of(module)?;
    let devices = module.devices();
    let devices = &devices[..if options.quick {
        devices.len().min(1)
    } else {
        devices.len()
    }];
    let (mut measurements, mut sources): (Vec<Measurement>, Vec<Source>) = Default::default();
    let mut subjects: Vec<(String, Box<dyn Subject>)> = Vec::new();
    let mut not_run = Vec::new();
    if devices.is_empty() {
        not_run.push(format!("{id} supports no device that the rig has."));
    }
    for device in devices {
        control.check()?;
        for measurement in of_conformance(device, &conformance::run(module, device, control)) {
            measurements.push(measurement);
            sources.push(Source::Conformance);
        }
        control.check()?;
        let measured = subject::load(module, device).and_then(|subject| {
            let rows = motion::run(
                subject.as_ref(),
                &motion_plan(&id, device, options, control),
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
                subjects.push((device.clone(), subject));
            }
            Err(error) => not_run.push(format!("{id} on {device}: {error}")),
        }
    }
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
    };
    assemble::report(header, measurements, |index, expected| {
        match &sources[index] {
            Source::Conformance => None,
            Source::Reading(reading) => reading.evidence.as_ref().and_then(sound_plot),
            Source::Row(device, row) => {
                let (device, subject) = &subjects[*device];
                motion::take(
                    subject.as_ref(),
                    &motion_plan(&id, device, options, control),
                    row,
                )
                .ok()
                .map(|take| fault_plot(row, expected, &take))
            }
        }
    })
}
