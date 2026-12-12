//! `BindingLayers`: which keys a binding has. The service resolves each action through an ordered list of layers; the first layer that has an answer wins. Today there is one layer,
//! the module's default (what its `[[shortcut]]` declares). Device overrides (settings) and an exported layer come later as further layers in the same list: resolution stays here.
use crate::key_pair::KeyPair;
use crate::key_range::KeyRange;

/// The default keys of an action on one device, an entry of the module's `dk_shortcut_def` (`keys[]`): device id 0 is an unused entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DefaultKeys {
    device: u32,
    keys: KeyPair,
}

impl DefaultKeys {
    pub const fn new(device: u32, hold: u8, press: u8, count: u8) -> DefaultKeys {
        DefaultKeys {
            device,
            keys: KeyPair::new(hold, KeyRange::new(press, count)),
        }
    }
}

/// One source of keys for an action.
#[derive(Clone, Copy)]
enum Layer {
    /// The keys the module declares.
    ModuleDefault,
}

impl Layer {
    /// This layer's keys for `action`, `None` when it has no answer (then the next layer decides).
    fn keys(&self, _action: u32, default: KeyPair) -> Option<KeyPair> {
        match self {
            Layer::ModuleDefault => Some(default),
        }
    }
}

/// The layers, first to last.
const LAYERS: [Layer; 1] = [Layer::ModuleDefault];

/// The ordered layers. Holds no state yet (the layers are fixed), so all-zero bytes are its initial state.
pub struct BindingLayers;

impl BindingLayers {
    pub const fn new() -> BindingLayers {
        BindingLayers
    }

    /// The module-default layer for the device with runtime id `device_id`: the keys of its entry in `entries`, `None` when the module declares none for this device (the binding
    /// is then not made, as for a key the device lacks). The one place that picks a device's entry.
    pub fn module_default(&self, device_id: u32, entries: &[DefaultKeys]) -> Option<KeyPair> {
        entries
            .iter()
            .find(|e| e.device != 0 && e.device == device_id)
            .map(|e| e.keys)
    }

    /// The keys of `action`, whose module declares `default`.
    pub fn resolve(&self, action: u32, default: KeyPair) -> KeyPair {
        LAYERS
            .iter()
            .find_map(|layer| layer.keys(action, default))
            .unwrap_or(default)
    }
}

impl Default for BindingLayers {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
