//! A release as the views name it, such as `dt2-1.17`.

use serde::Serialize;

use crate::symbols::{PORTS, PortFingerprint};

/// Which OS of which device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Release {
    pub(crate) device: String,
    pub(crate) firmware: String,
}

impl Release {
    /// Also of an old release that no port describes.
    pub(super) fn of(release: &str) -> Self {
        let device = device_of(release);
        let firmware = release
            .strip_prefix(&device)
            .and_then(|rest| rest.strip_prefix('-'))
            .unwrap_or_default();
        Self {
            firmware: firmware.into(),
            device,
        }
    }
}

pub(super) fn port_of(release: &str) -> Option<&'static PortFingerprint> {
    PORTS.iter().find(|port| port.id == release)
}

/// The device of a release, also of an old one that no port describes; the release itself when no port
/// knows the device.
pub(super) fn device_of(release: &str) -> String {
    let same_device = |port: &&PortFingerprint| {
        release
            .strip_prefix(port.device)
            .is_some_and(|version| version.starts_with('-'))
    };
    port_of(release)
        .or_else(|| PORTS.iter().find(same_device))
        .map_or_else(|| release.into(), |port| port.device.into())
}
