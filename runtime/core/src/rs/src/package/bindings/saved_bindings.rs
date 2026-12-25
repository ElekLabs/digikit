//! `SavedBindings`: the saved form of the user's changes to the bindings of one module, in one scope (docs/plans/shortcuts.md 9.6): the value of the setting `~b/<module id>`.
//!
//! The value is a version byte and then entries. An entry is a length byte (the bytes that follow it) and, for length 10: the action id hash (u32 BE), the source kind, the state
//! (0: the four bytes are the source; 1: the module's default) and the source. An action may have several entries. An entry of another length, or a kind or state this runtime does
//! not know, is not read and is written back as it was.

use super::source::Source;
use dkrt_abi::binding::{ItemId, SourceKind};
use dkrt_sdk::limits;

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

    /// The value `read` wrote into its buffer: it answers the value's length. `Err` is the answer of `read`.
    pub(super) fn read<E>(
        read: impl FnOnce(&mut [u8]) -> Result<usize, E>,
    ) -> Result<SavedBindings, E> {
        let mut saved = SavedBindings::new();
        let len = read(&mut saved.bytes)?.min(VALUE_MAX);
        saved.len = len as u8;
        saved.unreadable = judge(saved.bytes());
        Ok(saved)
    }

    /// A value too long for any version this runtime reads, whose bytes it therefore does not hold.
    pub(super) fn too_long() -> SavedBindings {
        SavedBindings {
            unreadable: Some(Unreadable::Newer),
            ..SavedBindings::new()
        }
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

    /// The entries as they are stored, each with its length byte.
    fn stored(&self) -> impl Iterator<Item = &[u8]> {
        let mut rest = match self.unreadable {
            None => self.bytes().get(1..).unwrap_or(&[]),
            Some(_) => &[],
        };
        core::iter::from_fn(move || {
            let n = 1 + usize::from(*rest.first()?);
            let entry = rest.get(..n)?;
            rest = rest.get(n..)?;
            Some(entry)
        })
    }

    /// The entries this runtime reads, each with the action it is for.
    fn entries(&self) -> impl Iterator<Item = (ItemId, Choice)> + '_ {
        self.stored().filter_map(parse)
    }

    /// Is there a choice for `action` by a source of `kind`?
    pub(crate) fn decides(&self, action: ItemId, kind: SourceKind) -> bool {
        self.of(action, kind).next().is_some()
    }

    /// The choices for `action` by sources of `kind`.
    pub(crate) fn of(&self, action: ItemId, kind: SourceKind) -> impl Iterator<Item = Choice> + '_ {
        self.entries()
            .filter(move |(a, choice)| *a == action && choice.kind() == kind)
            .map(|(_, choice)| choice)
    }

    /// The sources of `kind` the user gave `action`.
    pub(crate) fn sources(
        &self,
        action: ItemId,
        kind: SourceKind,
    ) -> impl Iterator<Item = Source> + '_ {
        self.of(action, kind).filter_map(|choice| match choice {
            Choice::Keys(source) => Some(source),
            Choice::Default(_) => None,
        })
    }

    /// This value without the choices for `action` by sources of `kind`. A damaged value has none to keep; a newer one is not to be written, so callers refuse it first.
    pub(super) fn without(&self, action: ItemId, kind: SourceKind) -> SavedBindings {
        let mut next = SavedBindings::new();
        for entry in self.stored() {
            let ours = parse(entry).is_some_and(|(a, c)| a == action && c.kind() == kind);
            if !ours {
                // what was in the value fits again
                let _ = next.push(entry);
            }
        }
        next
    }

    /// This value with `choice` in place of the choices for `action` by sources of its kind; `None` when it has no room for it.
    pub(super) fn with(&self, action: ItemId, choice: Choice) -> Option<SavedBindings> {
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
        let mut next = self.without(action, choice.kind());
        next.push(&entry).then_some(next)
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
