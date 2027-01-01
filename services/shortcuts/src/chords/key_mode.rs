//! `KeyMode`: the keys that count only while a module has begun its mode, such as YES and NO while a module edits over the firmware's page. A mode is not a set of
//! actions: no list shows it and no other source operates it. One mode at a time.
//!
//! The decision is pure: the caller says whether the firmware's main page is on top, and runs the calls it gets back.
use super::KeyState;
use dkrt_abi::core_api::ModuleFn;
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_BUSY, E_CONTEXT, E_RANGE};

/// The most keys of one mode (`DK_SHORTCUT_MODE_KEYS`).
pub const MODE_KEYS: usize = 8;

/// One key of a mode: a logical key (`DK_KEY_*`) and the calls at its press and release.
#[derive(Clone, Copy)]
pub struct ModeKey {
    pub key: u32,
    pub on: Option<ModuleFn>,
    pub off: Option<ModuleFn>,
}

impl ModeKey {
    pub const NONE: ModeKey = ModeKey {
        key: 0,
        on: None,
        off: None,
    };
}

/// A call into the module of the mode: `f(arg, index)`, with `index` the key's place in the mode's table.
#[derive(Clone, Copy)]
pub struct KeyCall {
    pub owner: u8,
    pub generation: u16,
    pub f: ModuleFn,
    pub arg: *mut u8,
    pub index: u32,
}

/// What a press of a key is to the mode.
#[derive(Clone, Copy)]
pub enum ModePress {
    /// Not the mode's: every other rule applies.
    Other,
    /// The mode takes the press, and its repeats and release. The stock firmware does not see them and no binding fires for it.
    Taken(Option<KeyCall>),
}

/// The mode that is on. All-zero bytes are no mode.
pub struct KeyMode {
    /// The module of the mode (record index + 1); 0: no mode.
    owner: u8,
    generation: u16,
    arg: *mut u8,
    keys: [ModeKey; MODE_KEYS],
    /// The keys the mode took whose release has not come.
    taken: KeyState,
}

impl KeyMode {
    pub const fn new() -> KeyMode {
        KeyMode {
            owner: 0,
            generation: 0,
            arg: core::ptr::null_mut(),
            keys: [ModeKey::NONE; MODE_KEYS],
            taken: KeyState::new(),
        }
    }

    /// The module whose mode is on, or 0.
    pub fn owner(&self) -> u8 {
        self.owner
    }

    /// Turn the mode of module `owner` (at the load `generation`) on, with `keys`. The same module gives its table anew; another one is refused (`E_BUSY`).
    /// `E_CONTEXT` for no module; `E_RANGE` for no keys, more than `MODE_KEYS`, a key 0 or a key given twice. A refusal changes nothing.
    pub fn begin(
        &mut self,
        owner: u8,
        generation: u16,
        arg: *mut u8,
        keys: &[ModeKey],
    ) -> Result<(), Status> {
        if owner == 0 {
            return Err(E_CONTEXT);
        }
        if self.owner != 0 && self.owner != owner {
            return Err(E_BUSY);
        }
        let twice = |i: usize| keys[..i].iter().any(|k| k.key == keys[i].key);
        if keys.is_empty()
            || keys.len() > MODE_KEYS
            || (0..keys.len()).any(|i| keys[i].key == 0 || twice(i))
        {
            return Err(E_RANGE);
        }
        self.owner = owner;
        self.generation = generation;
        self.arg = arg;
        self.keys = [ModeKey::NONE; MODE_KEYS];
        self.keys[..keys.len()].copy_from_slice(keys);
        Ok(())
    }

    /// End the mode of module `owner`. For another module, or with no mode on, nothing is done.
    pub fn end(&mut self, owner: u8) {
        if owner != 0 && self.owner == owner {
            *self = KeyMode::new();
        }
    }

    /// Whether the mode that is on has `key`.
    pub fn has(&self, key: u32) -> bool {
        self.place(key).is_some()
    }

    fn place(&self, key: u32) -> Option<usize> {
        if self.owner == 0 || key == 0 {
            return None;
        }
        self.keys.iter().position(|k| k.key == key)
    }

    fn call(&self, at: usize, f: Option<ModuleFn>) -> Option<KeyCall> {
        f.map(|f| KeyCall {
            owner: self.owner,
            generation: self.generation,
            f,
            arg: self.arg,
            index: at as u32,
        })
    }

    /// A new press of `key`. The mode takes it only when it is `free`: over the firmware's main page (a menu, a popup, a question and a page of a module keep the
    /// key) and with no other key held (FUNC + YES, or a TRIG held, are the firmware's).
    pub fn press(&mut self, key: u32, free: bool) -> ModePress {
        match self.place(key) {
            Some(at) if free => {
                self.taken.press(key);
                ModePress::Taken(self.call(at, self.keys[at].on))
            }
            _ => ModePress::Other,
        }
    }

    /// The release of `key`: the call of a key the mode took, whatever is on top now.
    pub fn release(&mut self, key: u32) -> Option<KeyCall> {
        if !self.taken.is_held(key) {
            return None;
        }
        self.taken.release(key);
        let at = self.place(key)?;
        self.call(at, self.keys[at].off)
    }
}

impl Default for KeyMode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
