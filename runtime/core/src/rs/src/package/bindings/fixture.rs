//! A module's tables laid out in a `FakeCore` image the way the compiler lays them out, for the host tests of this directory: the count words, the entries (44 bytes for an action,
//! 16 for a binding) and the strings, with the `EXPORTS` items of the header table. A test breaks one byte of it to see one refusal.
use super::module_bindings::ModuleBindings;
use crate::package::bindings::reason::Refusal;
use core::ptr::NonNull;
use dkheader::name_hash;
use dkrt_abi::binding::{ModuleId, TargetId};

pub(crate) const SIZE: u32 = 0x1000;
pub(crate) const ACTIONS: u32 = 0x100;
pub(crate) const BINDINGS: u32 = 0x400;
pub(crate) const COUNTS: u32 = 0x700;
const STRINGS: u32 = 0x800;
pub(crate) const ACTION_STRIDE: u32 = 44;
pub(crate) const BINDING_STRIDE: u32 = 16;
/// The offset in the image where the module's code is (every callback of the fixture points here).
pub(crate) const ON: u32 = 0x200;
pub(crate) const OFF: u32 = 0x202;

/// An action of a test module: its id and label, an optional page it is for, and whether it has an `off`.
#[derive(Clone)]
pub(crate) struct Act {
    pub id: &'static str,
    pub label: &'static str,
    pub scope: Option<&'static str>,
    pub off: bool,
    pub count: u32,
}

pub(crate) fn action(id: &'static str, label: &'static str) -> Act {
    Act {
        id,
        label,
        scope: None,
        off: true,
        count: 0,
    }
}

/// A default binding of a test module: the target's id, the source kind and its four bytes.
#[derive(Clone)]
pub(crate) struct Bind(pub &'static str, pub u8, pub [u8; 4]);

pub(crate) fn key(target: &'static str, hold: u16, press: u16) -> Bind {
    let (h, p) = (hold.to_be_bytes(), press.to_be_bytes());
    Bind(target, 1, [h[0], h[1], p[0], p[1]])
}

pub(crate) fn cc(target: &'static str, number: u16) -> Bind {
    let n = number.to_be_bytes();
    Bind(target, 2, [n[0], n[1], 0, 0])
}

/// The module at `base`: its image bytes and the `EXPORTS` items of its header table.
pub(crate) struct Image {
    pub base: u32,
    pub bytes: Vec<u8>,
    pub exports: Vec<u8>,
}

impl Image {
    /// The word at the device address `at`.
    pub fn word(&self, at: u32) -> u32 {
        let o = (at - self.base) as usize;
        u32::from_be_bytes(self.bytes[o..o + 4].try_into().unwrap())
    }

    pub fn put(&mut self, at: u32, bytes: &[u8]) {
        let o = (at - self.base) as usize;
        self.bytes[o..o + bytes.len()].copy_from_slice(bytes);
    }

    pub fn put32(&mut self, at: u32, v: u32) {
        self.put(at, &v.to_be_bytes());
    }

    /// The address of field `field` of action `i`.
    pub fn action_field(&self, i: u32, field: u32) -> u32 {
        self.base + ACTIONS + ACTION_STRIDE * i + field
    }

    pub fn binding_field(&self, i: u32, field: u32) -> u32 {
        self.base + BINDINGS + BINDING_STRIDE * i + field
    }

    /// The exports of the module without the item for `name` (the table, or its count).
    pub fn without_export(&self, name: &str) -> Vec<u8> {
        let hash = name_hash(name).to_be_bytes();
        self.exports
            .chunks(8)
            .filter(|item| item[..4] != hash)
            .flatten()
            .copied()
            .collect()
    }

    /// Parse the tables of the module `id`.
    pub fn parse(&self, id: &[u8]) -> Result<ModuleBindings, Refusal> {
        self.parse_with(id, &self.exports)
    }

    /// Parse with `exports` in place of the module's own.
    pub fn parse_with(&self, id: &[u8], exports: &[u8]) -> Result<ModuleBindings, Refusal> {
        // a copy that lives as long as the view a test keeps, as a module's block does
        let image: &'static [u8] = self.bytes.clone().leak();
        // SAFETY: the copy is never freed.
        unsafe {
            ModuleBindings::parse(
                ModuleId(dkheader::name_hash_bytes(id)),
                NonNull::from(image).cast(),
                self.base,
                image.len() as u32,
                exports,
            )
        }
    }
}

/// The tables of a module whose image is at `base`. A table with no entries has no export.
pub(crate) fn lay_out(base: u32, actions: &[Act], bindings: &[Bind]) -> Image {
    let mut image = Image {
        base,
        bytes: vec![0; SIZE as usize],
        exports: vec![],
    };
    let mut text = base + STRINGS;
    let mut strings: Vec<(u32, &str)> = vec![];
    let mut string = |s: &'static str| {
        let at = text;
        strings.push((at, s));
        text += s.len() as u32 + 1;
        at
    };
    let mut words: Vec<(u32, u32)> = vec![];
    for (i, a) in actions.iter().enumerate() {
        let at = base + ACTIONS + ACTION_STRIDE * i as u32;
        words.push((at, ACTION_STRIDE));
        words.push((at + 4, string(a.id)));
        words.push((at + 8, string(a.label)));
        words.push((at + 12, 1));
        words.push((at + 16, a.count));
        words.push((at + 24, base + ON));
        words.push((at + 28, if a.off { base + OFF } else { 0 }));
        words.push((at + 36, 0x55));
        words.push((at + 40, a.scope.map_or(0, &mut string)));
    }
    words.push((base + COUNTS, actions.len() as u32));
    let mut raw: Vec<(u32, Vec<u8>)> = vec![];
    for (i, b) in bindings.iter().enumerate() {
        let at = base + BINDINGS + BINDING_STRIDE * i as u32;
        words.push((at, BINDING_STRIDE));
        words.push((at + 4, string(b.0)));
        raw.push((at + 8, vec![b.1, 0, 0, 0]));
        raw.push((at + 12, b.2.to_vec()));
    }
    words.push((base + COUNTS + 8, bindings.len() as u32));
    for (at, v) in words {
        image.put32(at, v);
    }
    for (at, bytes) in raw {
        image.put(at, &bytes);
    }
    for (at, s) in strings {
        image.put(at, s.as_bytes());
    }
    let mut exports: Vec<(u32, u32)> = vec![];
    if !actions.is_empty() {
        exports.push((name_hash("dk_module_actions"), ACTIONS));
        exports.push((name_hash("dk_module_actions_count"), COUNTS));
    }
    if !bindings.is_empty() {
        exports.push((name_hash("dk_module_bindings"), BINDINGS));
        exports.push((name_hash("dk_module_bindings_count"), COUNTS + 8));
    }
    image.exports = exports
        .iter()
        .flat_map(|(hash, offset)| [hash.to_be_bytes(), offset.to_be_bytes()].concat())
        .collect();
    image
}

pub(crate) fn target(module: &[u8], item: &str) -> TargetId {
    TargetId::new(dkheader::name_hash_bytes(module), name_hash(item))
}
