//! `DeviceLimits`: the numbers of one device, by name.

use crate::error::*;
use std::collections::BTreeMap;

/// The integers of `[limits]` and `[digikit]` of one device file, with the ones patchkit derives (`devdata::profile_values`): the chain's places among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceLimits {
    device: String,
    file: String,
    numbers: BTreeMap<String, u64>,
}

impl DeviceLimits {
    /// The numbers `numbers` of the device `device`, as `file` states them.
    pub fn new<K: Into<String>>(
        device: &str,
        file: &str,
        numbers: impl IntoIterator<Item = (K, u64)>,
    ) -> DeviceLimits {
        DeviceLimits {
            device: device.to_string(),
            file: file.to_string(),
            numbers: numbers.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        }
    }

    /// The numbers of the embedded device file of `device` (`dt2`).
    pub fn of(device: &str) -> Result<DeviceLimits> {
        let (_, numbers) = patchkit_firmware::devdata::profile_values()
            .into_iter()
            .find(|(short, _)| short == device)
            .ok_or_else(|| err!("no device file describes the runtime target {device}"))?;
        let file = patchkit_firmware::devdata::device_file(device)
            .ok_or_else(|| err!("no device file describes {device}"))?;
        Ok(DeviceLimits::new(device, &file, numbers))
    }

    /// The number `name`; an error names the file and the device.
    pub fn get(&self, name: &str) -> Result<u64> {
        self.find(name).ok_or_else(|| {
            err!(
                "devices/{} ({}): [limits] has no `{name}`",
                self.file,
                self.device
            )
        })
    }

    /// The number `name`, or none.
    pub fn find(&self, name: &str) -> Option<u64> {
        self.numbers.get(name).copied()
    }

    /// The number `name`, 0 for a device that has none.
    pub fn number(&self, name: &str) -> u64 {
        self.find(name).unwrap_or(0)
    }

    /// Every number, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u64)> {
        self.numbers.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

#[cfg(test)]
mod tests;
