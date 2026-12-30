//! `DeviceLimits`: the numbers of one device, by name.

use crate::error::*;
use std::collections::BTreeMap;

/// The integers of `[limits]` and `[digikit]` of one device file, with the ones patchkit derives (`devdata::profile_values`): the chain's places among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceLimits {
    device: String,
    file: String,
    numbers: BTreeMap<String, u64>,
    /// The numbers that size platform tables and are no number of the profile (`rows_b<N>`).
    sizes: BTreeMap<String, u64>,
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
            sizes: BTreeMap::new(),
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
        let mut limits = DeviceLimits::new(device, &file, numbers);
        if let Some(info) = patchkit_firmware::devdata::by_short(device) {
            limits.sizes = info.limits.clone();
        }
        Ok(limits)
    }

    /// The device (`dt2`).
    pub fn device(&self) -> &str {
        &self.device
    }

    /// The name of the device's file under `devices/`.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The number that sizes a platform table (`[limits]`, a `rows_b<N>` block), 0 when the device has none.
    pub fn size(&self, key: &str) -> u64 {
        self.sizes
            .get(key)
            .copied()
            .or_else(|| self.find(key))
            .unwrap_or(0)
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

    /// Every number, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u64)> {
        self.numbers.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

#[cfg(test)]
mod tests;
