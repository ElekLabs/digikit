//! `KeyBindings`: the key bindings of all modules, and the layers that decide which keys each action has. A binding is a hold key, a range of press keys (one key or a group) and the module's callbacks. The first owner of a key pair keeps
//! its binding; a later binding that clashes with it (the same hold key, a shared press key) stays in the table but disabled, so `unbind(owner)` of the first owner lets the next one
//! take over.
use super::BindingLayers;
use crate::chords::Precedence;
use crate::key_pair::KeyPair;
use crate::key_range::KeyRange;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::KEY_GROUP_BASE;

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
    /// The hash of the id of the page the binding is for (the action's `scope`); 0 for a global binding.
    pub scope: u32,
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
            scope: 0,
            action: 0,
            label: [0; LABEL_BYTES],
        }
    }
}

/// What `KeyBindings::add` did.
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

/// The bindings, in the order they were added, and the layers that resolve an action's keys. All-zero bytes are the empty table.
pub struct KeyBindings {
    items: [Binding; MAX_BINDINGS],
    layers: BindingLayers,
}

impl KeyBindings {
    pub const fn new() -> KeyBindings {
        KeyBindings {
            items: [Binding::free(); MAX_BINDINGS],
            layers: BindingLayers::new(),
        }
    }

    /// The keys of `action`, whose module declares `declared`: the layers decide (today the module's default alone).
    pub fn resolve(&self, action: u32, declared: KeyPair) -> KeyPair {
        self.layers.resolve(action, declared)
    }

    /// The keys a default key binding names on the device of `profile`: `hold` is a logical key, `press` a logical key or a key group, whose keys the profile gives. A group the
    /// device lacks has no keys (`lacks_key` then holds for the pair). The table is device-neutral; this is where a device meets it.
    pub fn declared(&self, profile: Option<&DeviceProfile>, hold: u16, press: u16) -> KeyPair {
        let press = if u32::from(press) > KEY_GROUP_BASE {
            profile
                .and_then(|p| p.key_group(u32::from(press)))
                .map_or(KeyRange::new(0, 1), |g| KeyRange::new(g.first, g.count))
        } else {
            KeyRange::new(press as u8, 1)
        };
        KeyPair::new(hold as u8, press)
    }

    /// The enabled binding that keeps keys that clash with `keys` in the scope of `owner` and `scope`, as the index: the global scope is one for all modules, a page's scope is its module's.
    fn keeper(&self, keys: KeyPair, owner: u8, scope: u32) -> Option<usize> {
        let mut i = 0;
        while i < MAX_BINDINGS {
            let b = &self.items[i];
            let same_scope = b.scope == scope && (scope == 0 || b.owner == owner);
            if b.owner != 0 && !b.disabled && same_scope && b.keys.clashes(&keys) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// Whether the binding at `index` is for a page and takes keys of an enabled global binding: while its page is on top it wins them.
    pub fn shadows_global(&self, index: usize) -> bool {
        let Some(b) = self.get(index).filter(|b| b.scope != 0 && !b.disabled) else {
            return false;
        };
        self.keeper(b.keys, b.owner, 0).is_some()
    }

    /// Add a binding (`b.owner` is not 0). The first owner of clashing keys keeps them: a later binding that clashes is added disabled.
    pub fn bind(&mut self, b: Binding) -> Added {
        let keeper = if b.inactive {
            None
        } else {
            self.keeper(b.keys, b.owner, b.scope)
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
    pub fn unbind(&mut self, owner: u8) {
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
                let (keys, owner, scope) =
                    (self.items[i].keys, self.items[i].owner, self.items[i].scope);
                if self.keeper(keys, owner, scope).is_none() {
                    self.items[i].disabled = false;
                }
            }
            i += 1;
        }
    }

    /// Whether an enabled binding has `key` as its hold key: a press of it can begin a chord.
    pub fn starts(&self, key: u32) -> bool {
        self.items
            .iter()
            .any(|b| b.owner != 0 && !b.disabled && u32::from(b.keys.hold()) == key)
    }

    /// Whether `held(key)` is true for any key of an enabled binding (its hold key or a key of its press range): a chord is in progress.
    pub fn any_held(&self, held: impl Fn(u32) -> bool) -> bool {
        self.items.iter().any(|b| {
            b.owner != 0
                && !b.disabled
                && (held(u32::from(b.keys.hold()))
                    || (0..u32::from(b.keys.press().count()))
                        .filter_map(|i| b.keys.press().key(i))
                        .any(|k| held(u32::from(k))))
        })
    }

    /// Whether any enabled binding, of any scope, is completed by `pressed` while `held(key)` is true for its hold key: the cheap question before the page on top is asked.
    pub fn completes(&self, pressed: u32, held: impl Fn(u32) -> bool) -> bool {
        let mut i = 0;
        while i < MAX_BINDINGS {
            let b = &self.items[i];
            if b.owner != 0 && !b.disabled && b.keys.completed_by(pressed, &held).is_some() {
                return true;
            }
            i += 1;
        }
        false
    }

    /// The enabled binding that `pressed` completes while `held(key)` is true for its hold key, as `rule` orders them (the page's bindings, then the global ones; none at all when `rule` is silent): the index into the
    /// table and the index of `pressed` in the binding's range.
    pub fn completed(
        &self,
        pressed: u32,
        held: impl Fn(u32) -> bool,
        rule: &Precedence,
    ) -> Option<(usize, u32)> {
        if rule.is_silent() {
            return None;
        }
        for tier in Precedence::ORDER {
            let mut i = 0;
            while i < MAX_BINDINGS {
                let b = &self.items[i];
                if b.owner != 0 && !b.disabled && rule.tier(b.owner, b.scope) == Some(tier) {
                    if let Some(index) = b.keys.completed_by(pressed, &held) {
                        return Some((i, index));
                    }
                }
                i += 1;
            }
        }
        None
    }

    pub fn get(&self, index: usize) -> Option<&Binding> {
        self.items.get(index).filter(|b| b.owner != 0)
    }

    /// Bindings in the table (disabled ones too).
    pub fn count(&self) -> usize {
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

impl Default for KeyBindings {
    fn default() -> Self {
        Self::new()
    }
}

/// True when the device has no panel code for the hold key or a press key: the binding can never complete. A device with no profile has no keys.
pub fn lacks_key(profile: Option<&DeviceProfile>, keys: KeyPair) -> bool {
    profile.is_none_or(|p| {
        let missing = |k: u8| p.key_code(u32::from(k)) == 0;
        missing(keys.hold())
            || (0..u32::from(keys.press().count()))
                .filter_map(|i| keys.press().key(i))
                .any(missing)
    })
}
