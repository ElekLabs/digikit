use super::target::TargetKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Attachment {
    path: String,
    kind: String,
    name: String,
    /// The target the file came from, when it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target: Option<TargetKind>,
}

impl Attachment {
    pub(crate) fn new(
        name: String,
        kind: String,
        path: String,
        target: Option<TargetKind>,
    ) -> Self {
        Self {
            path,
            kind,
            name,
            target,
        }
    }

    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    #[cfg(test)]
    pub(crate) fn kind(&self) -> &str {
        &self.kind
    }
}
