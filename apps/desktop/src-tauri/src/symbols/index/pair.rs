use serde::Serialize;

use super::release::{device_of, port_of};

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
        Self {
            device: device_of(&release),
            sha256: port_of(&release).map(|port| port.stock),
            entry,
        }
    }
}
