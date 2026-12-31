//! A span of a play case.

use serde::{Deserialize, Serialize};

use super::Event;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    pub(crate) blocks: usize,
    /// The values of the first parameters, in declared order.
    pub(crate) values: Vec<f32>,
    /// The dry/wet mix from this step on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mix: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) each: Option<Each>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) event: Option<Event>,
}

/// A parameter that takes a new value in each block of the step.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Each {
    pub(crate) index: usize,
    pub(crate) values: Vec<f32>,
}
