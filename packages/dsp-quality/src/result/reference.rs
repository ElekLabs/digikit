//! Elektron's worst value under the same knob movements, as the stored stock measurements state it (`worst`: the rows that
//! were judged and are not excluded, `motion::captured::limit`).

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

    pub(crate) fn of(stored: &Value) -> Self {
        let worst = |name: &str| stored["worst"][name]["db"].as_f64();
        Self {
            click: worst("click"),
            zipper: worst("zipper"),
        }
    }
}
