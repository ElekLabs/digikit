use serde::Serialize;

use crate::symbols::PORTS;

/// The matching function of the paired release.
#[derive(Debug, Serialize)]
pub(crate) struct Pair {
    pub(crate) device: String,
    /// The stock hash of the release; none when no port describes it.
    pub(crate) sha256: Option<&'static str>,
    pub(crate) entry: i64,
}

impl Pair {
    /// `release` as the views name it.
    pub(super) fn of(release: String, entry: i64) -> Self {
        let port = PORTS.iter().find(|port| port.id == release);
        Self {
            device: port.map_or(release, |port| port.device.into()),
            sha256: port.map(|port| port.stock),
            entry,
        }
    }
}
