//! The result of one module, and the set of results that a file holds.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    expectation::Expectations, measurement::Measurement, module_test::TestResult, outcome::Outcome,
    plot::Plot, reference::Reference, verdict::Verdict,
};

pub(super) const SCHEMA: &str = "dk.dsp-baseline/1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub(crate) module: String,
    pub(crate) name: String,
    pub(crate) version: String,
    /// Of what was measured (`suite::stamp`): another digest now says that the result is outdated.
    pub(crate) digest: String,
    pub(crate) date_ms: u64,
    pub(crate) quick: bool,
    /// "device path" or "rig only".
    pub(crate) path: String,
    pub(crate) devices: Vec<String>,
    pub(crate) seconds: f64,
    pub(crate) measurements: Vec<Measurement>,
    pub(crate) expectations: Expectations,
    pub(crate) outcomes: Vec<Outcome>,
    pub(crate) verdict: Verdict,
    pub(crate) reference: Reference,
    pub(crate) plots: BTreeMap<String, Plot>,
    /// Devices that did not run, with the reason.
    pub(crate) not_run: Vec<String>,
    /// The cases of the module's own test files.
    #[serde(default)]
    pub(crate) tests: Vec<TestResult>,
}

impl Report {
    pub fn module(&self) -> &str {
        &self.module
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn date_ms(&self) -> u64 {
        self.date_ms
    }

    pub fn not_run(&self) -> &[String] {
        &self.not_run
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportSet {
    pub schema: String,
    pub reports: Vec<Report>,
}

impl ReportSet {
    pub fn new(reports: Vec<Report>) -> Self {
        Self {
            schema: SCHEMA.into(),
            reports,
        }
    }
}
