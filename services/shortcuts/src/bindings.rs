//! `BindingTable`: the key bindings of all modules. A binding is a hold key, a range of press keys (one key or a group) and the module's callbacks. The first owner of a key pair keeps
//! its binding; a later binding that clashes with it (the same hold key, a shared press key) stays in the table but disabled, so `remove(owner)` of the first owner lets the next one
//! take over.
mod binding_layers;
pub use binding_layers::{BindingLayers, DefaultKeys};

use crate::key_pair::KeyPair;
use dkrt_abi::module_callback::ModuleCallback;

/// Bindings the table holds, all modules together (`[limits.max] shortcut_bindings` of sdk/sdk.toml).
pub const MAX_BINDINGS: usize = dkrt_sdk::limits::SHORTCUT_BINDINGS;
/// Bytes of a label.
pub const LABEL_BYTES: usize = 24;

/// One binding of the table.
#[derive(Clone, Copy)]
pub struct Binding {
    /// The module record index + 1; 0: the entry is free.
    pub owner: u8,
    /// Hold `keys.hold()`, press a key of `keys.press()`.
    pub keys: KeyPair,
    /// The binding does nothing: another owner's binding that clashes is enabled, or `inactive`.
    pub disabled: bool,
    /// A key of the binding has no panel code on this device. Such a binding is never the keeper of its keys and stays disabled for good.
    pub inactive: bool,
    /// `on` and `off` of the shortcut: they get the index of the press key in the binding's range (0 for a single key) and run as their module (`ModuleCallback::call`). Both belong to `owner`.
    pub on: Option<ModuleCallback>,
    pub off: Option<ModuleCallback>,
    /// The action's id hash (`name_hash` of the id in the module's `[[shortcut]]`): for a later list and for overrides.
    pub action: u32,
    /// NUL padded: for a later list and help page.
    pub label: [u8; LABEL_BYTES],
}

impl Binding {
    pub const fn free() -> Binding {
        Binding {
            owner: 0,
            keys: KeyPair::none(),
            disabled: false,
            inactive: false,
            on: None,
            off: None,
            action: 0,
            label: [0; LABEL_BYTES],
        }
    }
}

/// What `BindingTable::add` did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Added {
    /// The binding is enabled.
    Enabled,
    /// Another owner keeps keys that clash: the binding is in the table but disabled. `owner` is that owner.
    Disabled { owner: u8 },
    /// A key has no code on this device: the binding is in the table, disabled, and keeps nothing.
    Inactive,
    /// No room.
    Full,
}

/// The bindings, in the order they were added. All-zero bytes are the empty table.
pub struct BindingTable {
    items: [Binding; MAX_BINDINGS],
}

impl BindingTable {
    pub const fn new() -> BindingTable {
        BindingTable {
            items: [Binding::free(); MAX_BINDINGS],
        }
    }

    /// The enabled binding whose keys clash with `keys`, as the index.
    fn keeper(&self, keys: KeyPair) -> Option<usize> {
        let mut i = 0;
        while i < MAX_BINDINGS {
            let b = &self.items[i];
            if b.owner != 0 && !b.disabled && b.keys.clashes(&keys) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// Add a binding (`b.owner` is not 0). The first owner of clashing keys keeps them: a later binding that clashes is added disabled.
    pub fn add(&mut self, b: Binding) -> Added {
        let keeper = if b.inactive {
            None
        } else {
            self.keeper(b.keys)
        };
        let mut i = 0;
        while i < MAX_BINDINGS {
            if self.items[i].owner == 0 {
                self.items[i] = b;
                if b.inactive {
                    self.items[i].disabled = true;
                    return Added::Inactive;
                }
                return match keeper {
                    Some(k) => {
                        self.items[i].disabled = true;
                        Added::Disabled {
                            owner: self.items[k].owner,
                        }
                    }
                    None => {
                        self.items[i].disabled = false;
                        Added::Enabled
                    }
                };
            }
            i += 1;
        }
        Added::Full
    }

    /// Drop every binding of `owner`. A disabled binding whose keeper is gone becomes enabled (the earliest one of each clash).
    pub fn remove(&mut self, owner: u8) {
        let mut i = 0;
        while i < MAX_BINDINGS {
            if self.items[i].owner == owner {
                self.items[i] = Binding::free();
            }
            i += 1;
        }
        i = 0;
        while i < MAX_BINDINGS {
            if self.items[i].owner != 0 && self.items[i].disabled && !self.items[i].inactive {
                let keys = self.items[i].keys;
                if self.keeper(keys).is_none() {
                    self.items[i].disabled = false;
                }
            }
            i += 1;
        }
    }

    /// The enabled binding that `pressed` completes while `held(key)` is true for its hold key: the index into the table and the index of `pressed` in the binding's range.
    pub fn completed(&self, pressed: u32, held: impl Fn(u32) -> bool) -> Option<(usize, u32)> {
        let mut i = 0;
        while i < MAX_BINDINGS {
            let b = &self.items[i];
            if b.owner != 0 && !b.disabled {
                if let Some(index) = b.keys.completed_by(pressed, &held) {
                    return Some((i, index));
                }
            }
            i += 1;
        }
        None
    }

    pub fn get(&self, index: usize) -> Option<&Binding> {
        self.items.get(index).filter(|b| b.owner != 0)
    }

    /// Bindings in the table (disabled ones too).
    pub fn len(&self) -> usize {
        let mut n = 0;
        let mut i = 0;
        while i < MAX_BINDINGS {
            if self.items[i].owner != 0 {
                n += 1;
            }
            i += 1;
        }
        n
    }

    /// Bindings of `owner` (0 is no owner: a free entry is no binding).
    pub fn count_of(&self, owner: u8) -> usize {
        if owner == 0 {
            return 0;
        }
        let mut n = 0;
        let mut i = 0;
        while i < MAX_BINDINGS {
            if self.items[i].owner == owner {
                n += 1;
            }
            i += 1;
        }
        n
    }
}
