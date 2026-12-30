//! What is expected of the measured values: bounds, their level and the exceptions, as data (`expectations.json`).

use serde::{Deserialize, Serialize};

use super::{
    level::Level,
    measurement::{Measurement, Test},
};

const STORED: &str = include_str!("../../expectations.json");

/// A knob (or with no knob, a whole module) that the expectation does not apply to.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Exempt {
    pub(crate) module: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) knob: Option<String>,
    pub(crate) reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Expectation {
    pub(crate) id: String,
    pub(crate) test: Test,
    /// None: every check of the test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) check: Option<String>,
    pub(crate) level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) at_most: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) at_least: Option<f64>,
    /// The bound with its unit, as a view shows it.
    pub(crate) limit: String,
    /// The bound waits for a decision.
    #[serde(default)]
    pub(crate) provisional: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) exempt: Vec<Exempt>,
    /// A value whose share of the signal is at most this is too small a part of it to count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) min_share: Option<f64>,
    /// Knobs (by name, any case) with no stock measurement to set the bound against: sample positions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) no_reference: Vec<String>,
}

impl Expectation {
    /// How far `value` is past the bound; 0 or less when it holds.
    pub(crate) fn over(&self, value: f64) -> f64 {
        let above = self.at_most.map(|bound| value - bound);
        let below = self.at_least.map(|bound| bound - value);
        above.into_iter().chain(below).fold(f64::MIN, f64::max)
    }

    /// The bound as a number, for a limit line.
    pub(crate) fn bound(&self) -> f64 {
        self.at_most.or(self.at_least).unwrap_or(0.0)
    }

    pub(crate) fn too_small(&self, share: Option<f64>) -> bool {
        matches!((self.min_share, share), (Some(min), Some(share)) if share <= min)
    }

    pub(crate) fn unreferenced(&self, knob: Option<&str>) -> bool {
        knob.is_some_and(|knob| {
            self.no_reference
                .iter()
                .any(|name| name.eq_ignore_ascii_case(knob))
        })
    }

    pub(crate) fn exception(&self, module: &str, knob: Option<&str>) -> Option<&Exempt> {
        self.exempt
            .iter()
            .find(|e| e.module == module && e.knob.as_deref().is_none_or(|k| Some(k) == knob))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Expectations {
    pub(crate) expectations: Vec<Expectation>,
}

impl Expectations {
    pub(crate) fn stored() -> Result<Self, String> {
        serde_json::from_str(STORED).map_err(|e| format!("expectations.json: {e}"))
    }

    pub(crate) fn of(&self, measurement: &Measurement) -> Option<&Expectation> {
        self.expectations.iter().find(|e| {
            e.test == measurement.test
                && e.check
                    .as_deref()
                    .is_none_or(|check| check == measurement.check)
        })
    }

    pub(crate) fn provisional(&self, level: Level) -> bool {
        self.expectations
            .iter()
            .any(|e| e.level == level && e.provisional)
    }
}
