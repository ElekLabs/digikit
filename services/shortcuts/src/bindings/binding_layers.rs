//! `BindingLayers`: which keys a binding has. The service resolves each action through an ordered list of layers; the first layer that has an answer wins. Today there is one layer,
//! the module's default (the keys its `dk_module_key_bindings` table declares). Device overrides (settings) and an exported layer come later as further layers in the same list: resolution stays here.
use crate::key_pair::KeyPair;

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
