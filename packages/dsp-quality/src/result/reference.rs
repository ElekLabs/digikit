//! Elektron's worst value under the same knob movements, from the stored stock measurements.

use serde::{Deserialize, Serialize};
use serde_json::Value;

const STORED: &str = include_str!("../../reference/stock-motion.json");

/// By expectation id.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Reference {
    pub(crate) click: Option<f64>,
    pub(crate) zipper: Option<f64>,
}

impl Reference {
    pub(crate) fn stock() -> Self {
        serde_json::from_str::<Value>(STORED).map_or_else(|_| Self::default(), |v| Self::of(&v))
    }

    /// The loudest fault that a stock knob adds. Knobs that ask for new sound are left out: a pitch knob and the sample start.
    pub(crate) fn of(stored: &Value) -> Self {
        let worst = |name: &str| {
            stored["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|row| {
                    row["pitch"] != true
                        && row["knob"] != "sample start"
                        && row["unjudged"].is_null()
                        && row[format!("{name}_blind")] != true
                })
                .filter_map(|row| {
                    let moving = row[name]["moving_db"].as_f64()?;
                    let rest = row[name]["rest_db"].as_f64()?;
                    (moving - rest >= 6.0).then_some(moving)
                })
                .reduce(f64::max)
        };
        Self {
            click: worst("click"),
            zipper: worst("zipper"),
        }
    }
}
