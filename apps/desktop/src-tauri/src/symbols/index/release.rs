//! A release as the views name it, such as `dt2-1.17`.

use crate::symbols::{PORTS, PortFingerprint};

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
