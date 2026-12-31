//! A sample of the pool that a play case publishes.

use serde::{Deserialize, Serialize};

/// A sample in a slot of the pool.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Load {
    pub(crate) slot: u32,
    #[serde(flatten)]
    pub(crate) sample: Sample,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) state: Option<PoolState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) followed_by: Option<Sample>,
}

/// A file of int16 words beside the test file: the left plane, then the right one (none for mono).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Sample {
    pub(crate) file: String,
    pub(crate) frames: u32,
    pub(crate) rate: u32,
    pub(crate) channels: u32,
}

/// An entry that no voice can play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum PoolState {
    #[serde(rename = "not ready")]
    NotReady,
    #[serde(rename = "closed")]
    Closed,
    #[serde(rename = "bad format")]
    BadFormat,
    #[serde(rename = "empty")]
    Empty,
}
