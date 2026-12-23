//! A module's tables laid out in a `FakeCore` image the way the compiler lays them out, for the host tests of this directory: the count words, the entries (44 bytes for an action,
//! 16 for a binding) and the strings, with the `EXPORTS` items of the header table. A test breaks one byte of it to see one refusal.
use super::module_bindings::ModuleBindings;
use crate::package::bindings::reason::Refusal;
use core::ops::Range;
use dkheader::name_hash;
use dkrt_abi::binding::{ModuleId, TargetId};
use dkrt_test_support::FakeCore;

pub(super) const SIZE: u32 = 0x1000;
pub(super) const ACTIONS: u32 = 0x100;
pub(super) const BINDINGS: u32 = 0x400;
pub(super) const COUNTS: u32 = 0x700;
const STRINGS: u32 = 0x800;
pub(super) const ACTION_STRIDE: u32 = 44;
pub(super) const BINDING_STRIDE: u32 = 16;
/// The offset in the image where the module's code is (every callback of the fixture points here).
pub(super) const ON: u32 = 0x200;
pub(super) const OFF: u32 = 0x202;

/// An action of a test module: its id and label, an optional page it is for, and whether it has an `off`.
#[derive(Clone)]
pub(super) struct Act {
    pub id: &'static str,
    pub label: &'static str,
    pub scope: Option<&'static str>,
    pub off: bool,
}

pub(super) fn action(id: &'static str, label: &'static str) -> Act {
    Act {
        id,
        label,
        scope: None,
        off: true,
    }
}

/// A default binding of a test module: the target's id, the source kind and its four bytes.
#[derive(Clone)]
pub(super) struct Bind(pub &'static str, pub u8, pub [u8; 4]);

pub(super) fn key(target: &'static str, hold: u16, press: u16) -> Bind {
    let (h, p) = (hold.to_be_bytes(), press.to_be_bytes());
    Bind(target, 1, [h[0], h[1], p[0], p[1]])
}

pub(super) fn cc(target: &'static str, number: u16) -> Bind {
    let n = number.to_be_bytes();
    Bind(target, 2, [n[0], n[1], 0, 0])
}

pub(super) fn put(core: &FakeCore, at: u32, bytes: &[u8]) {
    let mut mem = core.mem.borrow_mut();
    for (i, b) in bytes.iter().enumerate() {
        let a = at + i as u32;
        let shift = 8 * (3 - (a & 3));
        let w = mem.entry(a & !3).or_insert(0);
        *w = (*w & !(0xff << shift)) | (u32::from(*b) << shift);
    }
}

pub(super) fn put32(core: &FakeCore, at: u32, v: u32) {
    put(core, at, &v.to_be_bytes());
}

/// The module at `base` with its tables written to `core`.
pub(super) struct Image {
    pub base: u32,
    pub exports: Vec<u8>,
}

impl Image {
    pub fn range(&self) -> Range<u32> {
        self.base..self.base + SIZE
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
    pub fn parse(&self, core: &FakeCore, id: &[u8]) -> Result<ModuleBindings, Refusal> {
        ModuleBindings::parse(
            core,
            ModuleId(dkheader::name_hash_bytes(id)),
            self.range(),
            &self.exports,
        )
    }
}

/// Write the tables of a module whose image is at `base` into `core`. A table with no entries has no export.
pub(super) fn lay_out(core: &FakeCore, base: u32, actions: &[Act], bindings: &[Bind]) -> Image {
    core.fake_module_code(base..base + SIZE);
    let mut text = base + STRINGS;
    let mut string = |s: &str| {
        let at = text;
        put(core, at, s.as_bytes());
        put(core, at + s.len() as u32, &[0]);
        text += s.len() as u32 + 1;
        at
    };
    for (i, a) in actions.iter().enumerate() {
        let at = base + ACTIONS + ACTION_STRIDE * i as u32;
        put32(core, at, ACTION_STRIDE);
        put32(core, at + 4, string(a.id));
        put32(core, at + 8, string(a.label));
        put32(core, at + 12, 1);
        put32(core, at + 24, base + ON);
        put32(core, at + 28, if a.off { base + OFF } else { 0 });
        put32(core, at + 36, 0x55);
        put32(core, at + 40, a.scope.map_or(0, &mut string));
    }
    put32(core, base + COUNTS, actions.len() as u32);
    for (i, b) in bindings.iter().enumerate() {
        let at = base + BINDINGS + BINDING_STRIDE * i as u32;
        put32(core, at, BINDING_STRIDE);
        put32(core, at + 4, string(b.0));
        put(core, at + 8, &[b.1, 0, 0, 0]);
        put(core, at + 12, &b.2);
    }
    put32(core, base + COUNTS + 8, bindings.len() as u32);
    let mut exports: Vec<(u32, u32)> = vec![];
    if !actions.is_empty() {
        exports.push((name_hash("dk_module_actions"), ACTIONS));
        exports.push((name_hash("dk_module_actions_count"), COUNTS));
    }
    if !bindings.is_empty() {
        exports.push((name_hash("dk_module_bindings"), BINDINGS));
        exports.push((name_hash("dk_module_bindings_count"), COUNTS + 8));
    }
    Image {
        base,
        exports: exports
            .iter()
            .flat_map(|(hash, offset)| [hash.to_be_bytes(), offset.to_be_bytes()].concat())
            .collect(),
    }
}

pub(super) fn target(module: &[u8], item: &str) -> TargetId {
    TargetId::new(dkheader::name_hash_bytes(module), name_hash(item))
}
