//! `SavedBindings`: the saved form of the user's changes to the bindings of one module, in one scope (docs/plans/shortcuts.md 9.6): the value of the setting `~b/<module id>`.
//!
//! The value is a version byte and then entries. An entry is a length byte (the bytes that follow it, 10 or more) and then the action id hash (u32 BE), the source kind, the state
//! (0: the four bytes are the source; 1: the module's default) and the source. An action may have several entries. A longer entry, or a kind or state this runtime does not know,
//! is not read and is written back as it was. An entry whose keys are none a user can have (`source::user_keys`), or not of the shape the action takes now (`DeclaredAction`: a
//! module update can change it), is no choice either: the action reads as if the entry were not there, and a new choice for it replaces the entry. A shorter length, or one past the end, makes the value damaged. An entry of an action the module no longer has is kept
//! until its room is needed (`set`).

use super::declared_action::DeclaredAction;
use super::source::{user_keys, Source};
use dkrt_abi::binding::{ItemId, SourceKind};
use dkrt_sdk::{binding_keys, limits};

const VERSION: u8 = 1;
/// The bytes of an entry after its length byte.
const BODY: usize = 10;
pub(super) const ENTRY_BYTES: usize = 1 + BODY;
/// The longest value: a module has no more entries than the shortcuts hold bindings.
pub(super) const VALUE_MAX: usize = 1 + limits::SHORTCUT_BINDINGS * ENTRY_BYTES;

const KEYS: u8 = 0;
const DEFAULT: u8 = 1;

/// What the user chose for an action, in one entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    Keys(Source),
    Default(SourceKind),
}

impl Choice {
    /// A saved key source must be keys a user can have, of the shape the action takes; a source of another kind is its input service's to read.
    fn is_usable(&self, group: bool) -> bool {
        match self {
            Choice::Keys(source) if source.kind() == SourceKind::KEY => {
                let code = source.code();
                let press = u16::from_be_bytes([code[2], code[3]]);
                user_keys(code) && binding_keys::is_group(press) == group
            }
            _ => true,
        }
    }

    fn kind(&self) -> SourceKind {
        match self {
            Choice::Keys(source) => source.kind(),
            Choice::Default(kind) => *kind,
        }
    }
}

/// Why a value is not read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Unreadable {
    /// A form of another version: kept, and never written over.
    Newer,
    /// Not the form of any version: may be written over.
    Damaged,
}

/// One value, as bytes. A value that is not readable holds no entry and keeps its bytes.
#[derive(Clone, Copy)]
pub(crate) struct SavedBindings {
    bytes: [u8; VALUE_MAX],
    len: u8,
    unreadable: Option<Unreadable>,
}

const _: () = assert!(VALUE_MAX <= u8::MAX as usize);

impl SavedBindings {
    /// No change of the user's.
    pub(crate) const fn new() -> SavedBindings {
        let mut bytes = [0; VALUE_MAX];
        bytes[0] = VERSION;
        SavedBindings {
            bytes,
            len: 1,
            unreadable: None,
        }
    }

    /// Take the value `read` writes into the buffer: it answers the value's length. `Err` is the answer of `read`; the value is then not to be used.
    pub(super) fn load<E>(
        &mut self,
        read: impl FnOnce(&mut [u8]) -> Result<usize, E>,
    ) -> Result<(), E> {
        let len = read(&mut self.bytes)?.min(VALUE_MAX);
        self.len = len as u8;
        self.unreadable = judge(self.bytes());
        Ok(())
    }

    /// No change of the user's again.
    pub(super) fn clear(&mut self) {
        self.bytes[0] = VERSION;
        (self.len, self.unreadable) = (1, None);
    }

    /// A value too long for any version this runtime reads, whose bytes it therefore does not hold.
    pub(super) fn too_long(&mut self) {
        self.clear();
        self.unreadable = Some(Unreadable::Newer);
    }

    pub(crate) fn unreadable(&self) -> Option<Unreadable> {
        self.unreadable
    }

    /// The version byte, for the log.
    pub(super) fn version(&self) -> u8 {
        self.bytes[0]
    }

    pub(super) fn bytes(&self) -> &[u8] {
        self.bytes.get(..usize::from(self.len)).unwrap_or(&[])
    }

    /// Does the value hold no entry at all?
    pub(super) fn is_empty(&self) -> bool {
        self.len <= 1
    }

    /// The next choice for `action` by a source of `kind`, from the byte `at` on (start at 1), which moves past it. One walk of the entries, for every reader.
    #[inline(never)]
    pub(crate) fn next_of(
        &self,
        at: &mut usize,
        action: DeclaredAction,
        kind: SourceKind,
    ) -> Option<Choice> {
        while self.unreadable.is_none() && *at < usize::from(self.len) {
            let end = *at + 1 + usize::from(*self.bytes.get(*at)?);
            let entry = self.bytes.get(*at..end).and_then(parse);
            *at = end;
            if let Some((a, choice)) = entry {
                if a == action.item && choice.kind() == kind && choice.is_usable(action.group) {
                    return Some(choice);
                }
            }
        }
        None
    }

    /// Is there a choice for `action` by a source of `kind`?
    pub(crate) fn decides(&self, action: DeclaredAction, kind: SourceKind) -> bool {
        self.next_of(&mut 1, action, kind).is_some()
    }

    /// The first source of `kind` the user gave `action`, from `at` on (as `next_of`).
    pub(crate) fn next_source(
        &self,
        at: &mut usize,
        action: DeclaredAction,
        kind: SourceKind,
    ) -> Option<Source> {
        while let Some(choice) = self.next_of(at, action, kind) {
            if let Choice::Keys(source) = choice {
                return Some(source);
            }
        }
        None
    }

    /// Is `choice` the one entry there is for `action` by sources of its kind?
    pub(super) fn holds(&self, action: DeclaredAction, choice: Choice) -> bool {
        let mut at = 1;
        self.next_of(&mut at, action, choice.kind()) == Some(choice)
            && self.next_of(&mut at, action, choice.kind()).is_none()
    }

    /// Take out the choices for `action` by sources of `kind`. A damaged value has none to keep; a newer one is not to be written, so callers refuse it first.
    pub(super) fn take_out(&mut self, action: ItemId, kind: SourceKind) {
        self.cut(|a, k| a == action && k == kind);
    }

    /// Put `choice` in place of the choices for `action` by sources of its kind. With no room left, an entry of an action `live` does not know gives way: `Ok` names it. `Err`:
    /// there is no room, and the value is not to be written.
    pub(super) fn set(
        &mut self,
        action: ItemId,
        choice: Choice,
        live: impl Fn(ItemId) -> bool,
    ) -> Result<Option<ItemId>, Full> {
        let mut entry = [0u8; ENTRY_BYTES];
        entry[0] = BODY as u8;
        entry[1..5].copy_from_slice(&action.0.to_be_bytes());
        entry[5] = choice.kind().0;
        match choice {
            Choice::Keys(source) => {
                entry[6] = KEYS;
                entry[7..].copy_from_slice(&source.code());
            }
            Choice::Default(_) => entry[6] = DEFAULT,
        }
        self.take_out(action, choice.kind());
        if self.push(&entry) {
            return Ok(None);
        }
        // one is enough: no entry is shorter than the new one
        let mut gone = None;
        self.cut(|a, _| {
            let first = gone.is_none() && !live(a);
            if first {
                gone = Some(a);
            }
            first
        });
        if gone.is_some() && self.push(&entry) {
            Ok(gone)
        } else {
            Err(Full)
        }
    }

    /// Close the gaps over the entries `out` names, in place. An entry this runtime does not read stays.
    fn cut(&mut self, mut out: impl FnMut(ItemId, SourceKind) -> bool) {
        if self.unreadable.is_some() {
            self.clear();
            return;
        }
        let (mut from, mut to) = (1, 1);
        while from < usize::from(self.len) {
            let end = from + 1 + usize::from(self.bytes[from]);
            let entry = self.bytes.get(from..end).and_then(parse);
            if entry.is_some_and(|(a, c)| out(a, c.kind())) {
                from = end;
                continue;
            }
            while from < end {
                self.bytes[to] = self.bytes[from];
                (from, to) = (from + 1, to + 1);
            }
        }
        self.len = to as u8;
    }

    fn push(&mut self, entry: &[u8]) -> bool {
        let at = usize::from(self.len);
        let Some(room) = self.bytes.get_mut(at..at + entry.len()) else {
            return false;
        };
        room.copy_from_slice(entry);
        self.len += entry.len() as u8;
        true
    }
}

/// A value with no room for another entry.
#[derive(Debug)]
pub(super) struct Full;

/// Whether `value` is of this version and whole.
fn judge(value: &[u8]) -> Option<Unreadable> {
    let (&version, mut rest) = match value.split_first() {
        Some(split) => split,
        None => return Some(Unreadable::Damaged),
    };
    if version != VERSION {
        return Some(Unreadable::Newer);
    }
    while let Some(&n) = rest.first() {
        let n = usize::from(n);
        match rest.get(1 + n..) {
            Some(after) if n >= BODY => rest = after,
            _ => return Some(Unreadable::Damaged),
        }
    }
    None
}

/// The entry `stored` (with its length byte), when this runtime reads it.
fn parse(stored: &[u8]) -> Option<(ItemId, Choice)> {
    let &[n, a, b, c, d, kind, state, s0, s1, s2, s3] = stored else {
        return None;
    };
    let kind = SourceKind(kind);
    let known = [
        SourceKind::KEY,
        SourceKind::CC,
        SourceKind::NRPN,
        SourceKind::NOTE,
    ];
    if usize::from(n) != BODY || !known.contains(&kind) {
        return None;
    }
    let choice = match state {
        KEYS => Choice::Keys(Source::new(kind, [s0, s1, s2, s3])),
        DEFAULT => Choice::Default(kind),
        _ => return None,
    };
    Some((ItemId(u32::from_be_bytes([a, b, c, d])), choice))
}

#[cfg(test)]
mod tests;
