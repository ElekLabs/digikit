//! The `ACTIONS` and `KEY_BINDINGS` entries: what a content module offers (actions) and how its defaults are triggered (key bindings), listed in the header so a tool reads them
//! without loading the module (docs/plans/shortcuts.md 8.8, 8.8b). Two tags, because the items differ in size: one tag holding both would pad a 12-byte binding to the 44 bytes of
//! an action. Each item carries the image offset of its entry in the module's own `dk_module_actions` or `dk_module_key_bindings` table, where the runtime reads the callbacks.
//!
//! - `ACTIONS` (44): u32 action id hash, u32 image offset of the `dk_action_def`, 24 bytes label (NUL padded), u16 kind (1 trigger, 2 value), u16 0, i32 min, i32 max.
//! - `KEY_BINDINGS` (12): u32 action id hash, u32 image offset of the `dk_key_binding_def`, u16 hold (a logical key), u16 press (a logical key or a key group).

use crate::{package_header::u32_at, table::tag, PackageHeader};

/// Bytes of one `ACTIONS` item.
pub const ACTION_BYTES: usize = 44;
/// Bytes of one `KEY_BINDINGS` item.
pub const KEY_BINDING_BYTES: usize = 12;
/// Bytes of an action's label field: 1 to 23 characters and the NUL.
pub const ACTION_LABEL_BYTES: usize = 24;

/// What an action does: it fires (`on`, `off`) or it takes a value in a range (`set`).
pub mod action_kind {
    pub const TRIGGER: u16 = 1;
    pub const VALUE: u16 = 2;
}

/// One `ACTIONS` item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionItem {
    id: u32,
    at: u32,
    label: [u8; ACTION_LABEL_BYTES],
    kind: u16,
    min: i32,
    max: i32,
}

impl ActionItem {
    /// `label` is 1 to 23 printable characters (space to tilde); `None` for any other.
    pub fn new(id: u32, at: u32, label: &str, kind: u16, min: i32, max: i32) -> Option<ActionItem> {
        let mut field = [0u8; ACTION_LABEL_BYTES];
        let b = label.as_bytes();
        if b.is_empty() || b.len() >= ACTION_LABEL_BYTES {
            return None;
        }
        field[..b.len()].copy_from_slice(b);
        let item = ActionItem {
            id,
            at,
            label: field,
            kind,
            min,
            max,
        };
        item.valid().then_some(item)
    }

    /// The label is 1 to 23 printable characters and a NUL, the rest NUL: a field of 24 characters with no NUL is refused, as `new` refuses a 24-character label.
    fn valid(&self) -> bool {
        let Some(n) = self.label.iter().position(|c| *c == 0) else {
            return false;
        };
        n != 0
            && self.label[..n].iter().all(|c| (0x20..=0x7e).contains(c))
            && self.label[n..].iter().all(|c| *c == 0)
            && (self.kind == action_kind::TRIGGER || self.kind == action_kind::VALUE)
    }

    /// The hash of the action id.
    pub fn id(&self) -> u32 {
        self.id
    }
    /// The image offset of the module's `dk_action_def`.
    pub fn at(&self) -> u32 {
        self.at
    }
    /// The label text.
    pub fn label(&self) -> &str {
        let n = self.label.iter().position(|c| *c == 0).unwrap_or(0);
        core::str::from_utf8(&self.label[..n]).unwrap_or("")
    }
    pub fn kind(&self) -> u16 {
        self.kind
    }
    pub fn min(&self) -> i32 {
        self.min
    }
    pub fn max(&self) -> i32 {
        self.max
    }

    /// Writes the item into the first `ACTION_BYTES` of `out`.
    pub(crate) fn write(&self, out: &mut [u8]) {
        out[0..4].copy_from_slice(&self.id.to_be_bytes());
        out[4..8].copy_from_slice(&self.at.to_be_bytes());
        out[8..32].copy_from_slice(&self.label);
        out[32..34].copy_from_slice(&self.kind.to_be_bytes());
        out[34..36].fill(0);
        out[36..40].copy_from_slice(&self.min.to_be_bytes());
        out[40..44].copy_from_slice(&self.max.to_be_bytes());
    }

    /// Reads an item; `None` for a short slice, a label that is not printable text, an unknown kind or a nonzero reserved half word.
    pub fn read(b: &[u8]) -> Option<ActionItem> {
        let b: &[u8; ACTION_BYTES] = b.get(..ACTION_BYTES)?.try_into().ok()?;
        let item = ActionItem {
            id: u32_at(b, 0),
            at: u32_at(b, 4),
            label: b[8..32].try_into().ok()?,
            kind: u16::from_be_bytes([b[32], b[33]]),
            min: u32_at(b, 36) as i32,
            max: u32_at(b, 40) as i32,
        };
        (item.valid() && b[34] == 0 && b[35] == 0).then_some(item)
    }
}

/// One `KEY_BINDINGS` item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyBindingItem {
    action: u32,
    at: u32,
    hold: u16,
    press: u16,
}

impl KeyBindingItem {
    pub fn new(action: u32, at: u32, hold: u16, press: u16) -> KeyBindingItem {
        KeyBindingItem {
            action,
            at,
            hold,
            press,
        }
    }
    /// The hash of the action id the binding triggers.
    pub fn action(&self) -> u32 {
        self.action
    }
    /// The image offset of the module's `dk_key_binding_def`.
    pub fn at(&self) -> u32 {
        self.at
    }
    pub fn hold(&self) -> u16 {
        self.hold
    }
    pub fn press(&self) -> u16 {
        self.press
    }

    pub(crate) fn write(&self, out: &mut [u8]) {
        out[0..4].copy_from_slice(&self.action.to_be_bytes());
        out[4..8].copy_from_slice(&self.at.to_be_bytes());
        out[8..10].copy_from_slice(&self.hold.to_be_bytes());
        out[10..12].copy_from_slice(&self.press.to_be_bytes());
    }

    /// Reads an item; `None` for a short slice.
    pub fn read(b: &[u8]) -> Option<KeyBindingItem> {
        let b = b.get(..KEY_BINDING_BYTES)?;
        Some(KeyBindingItem {
            action: u32_at(b, 0),
            at: u32_at(b, 4),
            hold: u16::from_be_bytes([b[8], b[9]]),
            press: u16::from_be_bytes([b[10], b[11]]),
        })
    }
}

/// Whether the item at `g` of the entry `tg` (`ACTIONS` or `KEY_BINDINGS`) holds the values the format defines.
pub(crate) fn shortcut_item_ok(tg: u16, body: &[u8], g: usize) -> bool {
    if tg == tag::ACTIONS {
        ActionItem::read(&body[g..]).is_some()
    } else {
        KeyBindingItem::read(&body[g..]).is_some_and(|k| k.hold != 0)
    }
}

/// The checked view of the shortcuts entries: the items of `ACTIONS` and of `KEY_BINDINGS`, whole items one after the other.
#[derive(Clone, Copy)]
pub struct ShortcutsTable<'a> {
    actions: &'a [u8],
    key_bindings: &'a [u8],
}

impl<'a> ShortcutsTable<'a> {
    /// The entries of a packed header.
    pub fn of(header: PackageHeader<'a>) -> ShortcutsTable<'a> {
        let items = |t| header.items(t).map_or(&[][..], |e| e.1);
        ShortcutsTable::from_items(items(tag::ACTIONS), items(tag::KEY_BINDINGS))
    }

    /// The items as bytes, from wherever they were copied (`CoreApi::header_items` gives a service the bytes of one tag): `actions` holds whole `ACTIONS` items and `key_bindings`
    /// whole `KEY_BINDINGS` items; an empty slice is a tag the module does not carry.
    pub fn from_items(actions: &'a [u8], key_bindings: &'a [u8]) -> ShortcutsTable<'a> {
        ShortcutsTable {
            actions,
            key_bindings,
        }
    }

    /// The `ACTIONS` items.
    pub fn actions(&self) -> impl Iterator<Item = ActionItem> + 'a {
        self.actions
            .as_chunks::<ACTION_BYTES>()
            .0
            .iter()
            .filter_map(|c| ActionItem::read(c))
    }

    /// The `KEY_BINDINGS` items.
    pub fn key_bindings(&self) -> impl Iterator<Item = KeyBindingItem> + 'a {
        self.key_bindings
            .as_chunks::<KEY_BINDING_BYTES>()
            .0
            .iter()
            .filter_map(|c| KeyBindingItem::read(c))
    }
}

#[cfg(test)]
mod tests;
