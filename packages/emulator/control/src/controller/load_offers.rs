//! What a firmware load offers the caller: the runtime and the DSP choice, by the device's data.

/// What the device of a firmware image offers the caller: the preferences of a load (`runtime`, `dsp`) apply only where it does.
/// An image that cannot be identified offers everything: the load then fails or proceeds on its own checks, as it always did.
pub(super) struct LoadOffers {
    /// `[digikit]` is in the device file: the digikit runtime can be patched in.
    pub(super) runtime: bool,
    /// The device has a DSP (`[capabilities] dsp = "sharc"`) or a peer CPU (`[emulator] peer`): there is something to switch.
    pub(super) dsp_choice: bool,
    /// The device registry did not parse: the offers fall back to everything, and the load report carries this error.
    pub(super) registry_error: Option<String>,
}

impl LoadOffers {
    pub(super) fn of(syx: &[u8]) -> Self {
        let all = Self {
            runtime: true,
            dsp_choice: true,
            registry_error: None,
        };
        let Ok(fw) = patchkit::firmware::Firmware::parse(syx) else {
            return all;
        };
        let short = fw.device.short();
        let Some(id) = patchkit::devdata::identities()
            .iter()
            .find(|i| i.short == short)
        else {
            return all;
        };
        let registry = match plusdrive_format::device_profile::Registry::load() {
            Ok(registry) => registry,
            Err(error) => {
                return Self {
                    registry_error: Some(format!("device registry: {error}")),
                    ..all
                };
            }
        };
        let peer = registry
            .devices()
            .iter()
            .any(|d| d.short == short && d.peer.is_some());
        Self::from_device(id.runtime_target, &id.capabilities.dsp, peer)
    }

    pub(super) fn from_device(runtime_target: bool, dsp: &str, peer: bool) -> Self {
        Self {
            runtime: runtime_target,
            dsp_choice: dsp == "sharc" || peer,
            registry_error: None,
        }
    }
}

#[cfg(test)]
mod tests;
