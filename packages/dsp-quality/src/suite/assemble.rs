//! A report from measurements: judge them against the expectations, plot the failures and give the verdict.

use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::result::{
    Expectation, Expectations, Measurement, Plot, Reference, Report, Status, TestResult, Verdict,
    collapse, judge,
};

/// What a report is of.
pub(super) struct Header {
    pub(super) module: String,
    pub(super) name: String,
    pub(super) version: String,
    pub(super) digest: String,
    pub(super) quick: bool,
    pub(super) path: String,
    pub(super) devices: Vec<String>,
    pub(super) seconds: f64,
    pub(super) not_run: Vec<String>,
    pub(super) tests: Vec<TestResult>,
}

/// `plot` draws the failure of the measurement with that index.
pub(super) fn report(
    header: Header,
    expectations: Expectations,
    measurements: Vec<Measurement>,
    mut plot: impl FnMut(usize, &Expectation) -> Option<Plot>,
) -> Result<Report, String> {
    let found = collapse(judge(&header.module, &measurements, &expectations));
    let mut plots = BTreeMap::new();
    let outcomes: Vec<_> = found
        .into_iter()
        .map(|candidate| {
            let mut outcome = candidate.outcome;
            if outcome.status == Status::Fail
                && let Some(expected) = expectations.of(&measurements[candidate.source])
                && let Some(made) = plot(candidate.source, expected)
            {
                let id = format!("plot-{}", plots.len());
                plots.insert(id.clone(), made);
                outcome.plot = Some(id);
            }
            outcome
        })
        .collect();
    Ok(Report {
        verdict: Verdict::of(&outcomes, &expectations, header.not_run.is_empty()),
        module: header.module,
        name: header.name,
        version: header.version,
        digest: header.digest,
        date_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0)),
        quick: header.quick,
        path: header.path,
        devices: header.devices,
        seconds: header.seconds,
        not_run: header.not_run,
        tests: header.tests,
        reference: Reference::stock(),
        measurements,
        expectations,
        outcomes,
        plots,
    })
}
