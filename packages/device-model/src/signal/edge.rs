//! [`Edge`]: one line of audio from a node to a node.

/// Audio from one node to another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) checked: bool,
    pub(super) open: Option<String>,
}

impl Edge {
    pub fn from(&self) -> &str {
        &self.from
    }

    pub fn to(&self) -> &str {
        &self.to
    }

    /// Whether the line was read from the firmware.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// What would settle an unproven line.
    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }
}
