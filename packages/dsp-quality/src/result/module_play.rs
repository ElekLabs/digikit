//! The result of one play of a module's own test file. It passes or fails; it belongs to no level.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestResult {
    /// The name of the test, and of the play in it.
    pub(crate) test: String,
    pub(crate) name: String,
    pub(crate) device: String,
    pub(crate) passed: bool,
    /// Why it failed.
    pub(crate) failures: Vec<String>,
}
