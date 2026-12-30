//! [`Row`]: the words of one entry, read and checked by the field list of its table. It is the one reader of every table: the device carries this loop once, and a table is only its
//! list of [`Field`]s.

use crate::{Entry, Fault, Memory};
use dkrt_sdk::declaration as layout;

/// The words of the longest entry, a parameter's.
const WORDS: usize = (layout::PARAMETER_DEF_BYTES / 4) as usize;
/// The longest text read; [`crate::check`] holds each to its own length.
const TEXT_MAX: usize = 64;

/// What the word of a field holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Number,
    /// Any pointer; what it points at is the reader's to judge.
    Pointer,
    /// A pointer to a function.
    Code,
    /// A pointer to a text.
    Text,
    /// A word of the author's own, a number or a pointer.
    Value,
}

/// One field of a table: its byte offset in an entry and what it holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Field {
    at: u8,
    kind: Kind,
}

impl Field {
    pub(crate) const fn new(at: u32, kind: Kind) -> Field {
        assert!(at.is_multiple_of(4) && at / 4 < WORDS as u32);
        Field { at: at as u8, kind }
    }
}

pub(crate) struct Row<'m, M: Memory> {
    memory: &'m M,
    words: [u32; WORDS],
    /// One bit per word that holds a pointer that is not null (an address may be 0, at pack time).
    present: u32,
}

impl<M: Memory> Clone for Row<'_, M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: Memory> Copy for Row<'_, M> {}

impl<'m, M: Memory> Row<'m, M> {
    /// The `fields` of `entry`, each checked: the first that does not read gives its offset and why. A field the entry is too short for reads as 0 or null.
    #[inline(never)]
    pub(crate) fn read(
        memory: &'m M,
        entry: &Entry,
        fields: &[Field],
    ) -> Result<Self, (u32, Fault)> {
        let mut row = Row {
            memory,
            words: [0; WORDS],
            present: 0,
        };
        for field in fields {
            let at = u32::from(field.at);
            let i = usize::from(field.at / 4);
            let value = match field.kind {
                Kind::Number => entry.plain(memory, at).map(Some),
                Kind::Value => entry.value(memory, at),
                _ => entry.pointer(memory, at),
            }
            .map_err(|fault| (at, fault))?;
            let Some(value) = value else {
                continue;
            };
            match field.kind {
                Kind::Text => {
                    memory.text(value, TEXT_MAX).map_err(|fault| (at, fault))?;
                }
                Kind::Code if !memory.is_code(value) => return Err((at, Fault::NotCode(value))),
                _ => {}
            }
            if let Some(word) = row.words.get_mut(i) {
                *word = value;
                row.present |= u32::from(field.kind != Kind::Number) << i;
            }
        }
        Ok(row)
    }

    /// The number at `field`.
    pub(crate) fn number(&self, field: u32) -> u32 {
        self.words.get((field / 4) as usize).copied().unwrap_or(0)
    }

    /// The address at `field`; `None` for a null pointer.
    pub(crate) fn pointer(&self, field: u32) -> Option<u32> {
        (self.present >> (field / 4) & 1 != 0).then(|| self.number(field))
    }

    /// The text `field` points at, if it points at one. It was checked when the row was read.
    #[inline(never)]
    pub(crate) fn optional_text(&self, field: u32) -> Option<&'m [u8]> {
        self.pointer(field)
            .map(|at| self.memory.text(at, TEXT_MAX).unwrap_or(&[]))
    }

    /// The same, a null pointer as the empty text.
    pub(crate) fn text(&self, field: u32) -> &'m [u8] {
        self.optional_text(field).unwrap_or(&[])
    }
}
