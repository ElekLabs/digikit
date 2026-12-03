use serde::{Deserialize, Serialize};

/// What the device last showed when the workspace used it (for the page to tell a changed device).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LastSeen {
    os: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runtime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image_id: Option<String>,
    at: String,
}

/// The hardware section: present once the workspace was used with a device.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Hardware {
    port: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_seen: Option<LastSeen>,
}

impl Hardware {
    pub(super) fn new(port: String) -> Self {
        Self {
            port,
            last_seen: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn port(&self) -> &str {
        &self.port
    }

    pub(super) fn set_port(&mut self, port: String) {
        self.port = port;
    }

    #[cfg(test)]
    pub(crate) fn last_seen(&self) -> Option<&LastSeen> {
        self.last_seen.as_ref()
    }

    pub(super) fn set_last_seen(&mut self, seen: LastSeen) {
        self.last_seen = Some(seen);
    }
}
