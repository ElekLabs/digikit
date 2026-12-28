//! `Aggregate`: how the units of one resource add up.

use serde::Deserialize;

/// How the units of one resource add up.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Aggregate {
    /// The units of all packages add up (the default).
    #[default]
    Sum,
    /// The largest unit counts, times `scale`.
    Max,
}
