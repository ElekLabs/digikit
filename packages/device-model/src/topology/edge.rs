//! [`Edge`]: one line of audio from a node to a node.

use super::Proof;

/// Audio from one node to another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) feedback: bool,
    pub(super) proof: Proof,
    pub(super) open: Option<String>,
}

impl Edge {
    pub fn from(&self) -> &str {
        &self.from
    }

    pub fn to(&self) -> &str {
        &self.to
    }

    /// The line leads back to a node that the sound already passed. The order of the nodes and the path of a track skip it.
    pub fn is_feedback(&self) -> bool {
        self.feedback
    }

    pub fn proof(&self) -> Proof {
        self.proof
    }

    /// What would settle in the firmware a line that was not read from it.
    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }
}
