//! `KeyBindings`: the key bindings of the loaded modules, the one table the service derives from the core (`refresh`) so that a key press is matched without asking. A binding is a hold key, a range of press keys (one key or a group) and the action it fires.
//! The first owner of a key pair keeps its binding (the list is in module load order); a later binding that clashes with it (the same hold key, a shared press key) stays in the table but `clashed`.
mod refresh;

use crate::chords::Precedence;
use crate::key_pair::KeyPair;
use crate::key_range::KeyRange;
use dkrt_abi::binding::TargetId;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::KEY_GROUP_BASE;

/// Bindings the table holds, all modules together (`[limits.max] shortcut_bindings` of sdk/sdk.toml).
pub const MAX_BINDINGS: usize = dkrt_sdk::limits::SHORTCUT_BINDINGS;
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
    /// The load generation of the file in the owner's record when the table was built: a module loaded anew is another module.
    pub generation: u16,
    /// The hash of the id of the page the binding is for (the action's `scope`); 0 for a global binding.
    pub scope: u32,
    /// The layer that decided the binding (`dkrt_abi::binding::layer`).
    pub layer: u8,
    /// The action the binding fires.
    pub target: TargetId,
}

impl Binding {
    /// The binding is made and fires: a binding that is neither `clashed` nor `inactive`. A free entry is none.
    pub const fn is_live(&self) -> bool {
        self.owner != 0 && !self.clashed && !self.inactive
    }

    /// The action's id hash.
    pub const fn action(&self) -> u32 {
        self.target.item.0
    }

    /// The same binding of the same load of its module: what a press that is active follows across a rebuild of the table.
    pub fn same_as(&self, other: &Binding) -> bool {
        self.owner == other.owner
            && self.generation == other.generation
            && self.target == other.target
            && self.keys == other.keys
    }

    pub const fn free() -> Binding {
        Binding {
            owner: 0,
            keys: KeyPair::none(),
            clashed: false,
            inactive: false,
            generation: 0,
            scope: 0,
            layer: 0,
            target: TargetId::new(0, 0),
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

/// The bindings, in the order they were added, and the revision of the core's list they were read at. All-zero bytes are the empty table of revision 0.
pub struct KeyBindings {
    items: [Binding; MAX_BINDINGS],
    revision: u32,
}

impl KeyBindings {
    pub const fn new() -> KeyBindings {
        KeyBindings {
            items: [Binding::free(); MAX_BINDINGS],
            revision: 0,
        }
    }

    /// The revision of the core's list the table holds.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// The place of the binding that is the same as `b` (`Binding::same_as`).
    pub fn position(&self, b: &Binding) -> Option<usize> {
        self.items.iter().position(|i| i.owner != 0 && i.same_as(b))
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
            let moving = except == Some((b.owner, b.action()));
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
            .find(|(_, b)| b.owner == owner && b.action() == action)
    }

    /// The live binding that keeps the keys of the `clashed` binding at `index`: its owner and action. `None` for a binding that is not clashed.
    pub fn keeper_of(&self, index: usize) -> Option<Clash> {
        self.keeping(index).map(|k| Clash {
            owner: k.owner,
            action: k.action(),
        })
    }

    /// The binding that keeps the keys of the `clashed` binding at `index`.
    fn keeping(&self, index: usize) -> Option<&Binding> {
        let b = self.get(index).filter(|b| b.clashed)?;
        let k = self.keeper(b.keys, b.owner, b.scope)?;
        Some(&self.items[k])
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
                    action: self.items[k].action(),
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
