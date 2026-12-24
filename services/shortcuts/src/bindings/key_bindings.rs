//! `KeyBindings`: the key bindings of all modules, and the layers that decide which keys each action has. A binding is a hold key, a range of press keys (one key or a group) and the module's callbacks. The first owner of a key pair keeps
//! its binding; a later binding that clashes with it (the same hold key, a shared press key) stays in the table but `clashed`, so `unbind(owner)` of the first owner lets the next one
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
    /// Another owner keeps keys that clash with these: the binding does nothing until its keeper is gone (`unbind`). Never set together with `inactive`.
    pub clashed: bool,
    /// A key of the binding has no panel code on this device. Such a binding does nothing for good and is never the keeper of its keys.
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
    /// The binding is made and fires: a binding that is neither `clashed` nor `inactive`. A free entry is none.
    pub const fn is_live(&self) -> bool {
        self.owner != 0 && !self.clashed && !self.inactive
    }

    pub const fn free() -> Binding {
        Binding {
            owner: 0,
            keys: KeyPair::none(),
            clashed: false,
            inactive: false,
            on: None,
            off: None,
            scope: 0,
            action: 0,
            label: [0; LABEL_BYTES],
        }
    }
}

/// The binding that keeps keys: the module that owns it and its action's id hash.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clash {
    pub owner: u8,
    pub action: u32,
}

/// What `KeyBindings::check` found for some keys: a key the device lacks (then nothing can be bound, and no clash is looked for), or the binding they clash with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChordCheck {
    pub inactive: bool,
    pub clash: Option<Clash>,
}

/// What `KeyBindings::add` did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Added {
    /// The binding is enabled.
    Enabled,
    /// Another owner keeps keys that clash: the binding is in the table but `clashed`. `owner` is that owner.
    Clashed { owner: u8 },
    /// A key has no code on this device: the binding is in the table, `inactive`, and keeps nothing.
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

    /// The live binding that keeps keys that clash with `keys` in the scope of `owner` and `scope`, as the index: the global scope is one for all modules, a page's scope is its module's.
    fn keeper(&self, keys: KeyPair, owner: u8, scope: u32) -> Option<usize> {
        self.keeper_but(keys, owner, scope, None)
    }

    /// As `keeper`, leaving out the binding of the action `except` (its owner and id hash): the binding that is being moved does not clash with its own old keys.
    fn keeper_but(
        &self,
        keys: KeyPair,
        owner: u8,
        scope: u32,
        except: Option<(u8, u32)>,
    ) -> Option<usize> {
        let mut i = 0;
        while i < MAX_BINDINGS {
            let b = &self.items[i];
            let same_scope = b.scope == scope && (scope == 0 || b.owner == owner);
            let moving = except == Some((b.owner, b.action));
            if b.is_live() && same_scope && !moving && b.keys.clashes(&keys) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// The binding of the action `action` (its id hash) of module `owner`, with its place in the table.
    pub fn of_action(&self, owner: u8, action: u32) -> Option<(usize, &Binding)> {
        (0..MAX_BINDINGS)
            .filter_map(|i| self.get(i).map(|b| (i, b)))
            .find(|(_, b)| b.owner == owner && b.action == action)
    }

    /// The live binding that keeps the keys of the `clashed` binding at `index`: its owner and action. `None` for a binding that is not clashed.
    pub fn keeper_of(&self, index: usize) -> Option<Clash> {
        let b = self.get(index).filter(|b| b.clashed)?;
        self.keeper(b.keys, b.owner, b.scope).map(|k| Clash {
            owner: self.items[k].owner,
            action: self.items[k].action,
        })
    }

    /// What the service can say about `keys` as the keys of the action `action` of module `owner` (in the scope `scope`) before they are bound: a key the device lacks, and the live
    /// binding of another action that has them. The one place that answers both, for a chord just captured as for any other candidate.
    pub fn check(
        &self,
        profile: Option<&DeviceProfile>,
        keys: KeyPair,
        owner: u8,
        action: u32,
        scope: u32,
    ) -> ChordCheck {
        let inactive = lacks_key(profile, keys);
        let clash = if inactive {
            None
        } else {
            self.keeper_but(keys, owner, scope, Some((owner, action)))
                .map(|k| Clash {
                    owner: self.items[k].owner,
                    action: self.items[k].action,
                })
        };
        ChordCheck { inactive, clash }
    }

    /// Whether the binding at `index` is for a page and takes keys of an enabled global binding: while its page is on top it wins them.
    pub fn shadows_global(&self, index: usize) -> bool {
        let Some(b) = self.get(index).filter(|b| b.scope != 0 && b.is_live()) else {
            return false;
        };
        self.keeper(b.keys, b.owner, 0).is_some()
    }

    /// Add a binding (`b.owner` is not 0). The first owner of clashing keys keeps them: a later binding that clashes is added `clashed`.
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
                    self.items[i].clashed = false;
                    return Added::Inactive;
                }
                return match keeper {
                    Some(k) => {
                        self.items[i].clashed = true;
                        Added::Clashed {
                            owner: self.items[k].owner,
                        }
                    }
                    None => {
                        self.items[i].clashed = false;
                        Added::Enabled
                    }
                };
            }
            i += 1;
        }
        Added::Full
    }

    /// Drop every binding of `owner`. A clashed binding whose keeper is gone becomes live (the earliest one of each clash).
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
            if self.items[i].owner != 0 && self.items[i].clashed {
                let (keys, owner, scope) =
                    (self.items[i].keys, self.items[i].owner, self.items[i].scope);
                if self.keeper(keys, owner, scope).is_none() {
                    self.items[i].clashed = false;
                }
            }
            i += 1;
        }
    }

    /// Whether a live binding has `key` as its hold key: a press of it can begin a chord.
    pub fn starts(&self, key: u32) -> bool {
        self.items
            .iter()
            .any(|b| b.is_live() && u32::from(b.keys.hold()) == key)
    }

    /// Whether `held(key)` is true for the hold key of an enabled binding: a chord is in progress. A chord is anchored by its hold key, never by a press key (the firmware does not always send the release of one).
    pub fn hold_down(&self, held: impl Fn(u32) -> bool) -> bool {
        self.items
            .iter()
            .any(|b| b.is_live() && held(u32::from(b.keys.hold())))
    }

    /// Whether any live binding, of any scope, is completed by `pressed` while `held(key)` is true for its hold key: the cheap question before the page on top is asked.
    pub fn completes(&self, pressed: u32, held: impl Fn(u32) -> bool) -> bool {
        let mut i = 0;
        while i < MAX_BINDINGS {
            let b = &self.items[i];
            if b.is_live() && b.keys.completed_by(pressed, &held).is_some() {
                return true;
            }
            i += 1;
        }
        false
    }

    /// The live binding that `pressed` completes while `held(key)` is true for its hold key, as `rule` orders them (the page's bindings, then the global ones; none at all when `rule` is silent): the index into the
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
                if b.is_live() && rule.tier(b.owner, b.scope) == Some(tier) {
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

    /// Bindings in the table (clashed and inactive ones too).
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
