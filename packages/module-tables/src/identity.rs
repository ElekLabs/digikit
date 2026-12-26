//! [`Identity`]: the three texts a machine and an effect start with.

use crate::{Entry, Fault, Memory};
use dkrt_sdk::declaration as layout;

/// The longest text read; [`crate::check`] holds each to its own length.
const TEXT_MAX: usize = 64;

/// The text at `field`; a null pointer gives the empty text.
pub(crate) fn text<'m, M: Memory>(
    memory: &'m M,
    entry: &Entry,
    field: u32,
) -> Result<&'m [u8], (u32, Fault)> {
    match entry.text(memory, field, TEXT_MAX) {
        Ok(text) => Ok(text.unwrap_or(&[])),
        Err(fault) => Err((field, fault)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Identity<'m> {
    id: &'m [u8],
    label: &'m [u8],
    short_label: &'m [u8],
}

impl<'m> Identity<'m> {
    pub(crate) fn read<M: Memory>(memory: &'m M, entry: &Entry) -> Result<Self, (u32, Fault)> {
        Ok(Identity {
            id: text(memory, entry, layout::IDENTITY_DEF_ID)?,
            label: text(memory, entry, layout::IDENTITY_DEF_LABEL)?,
            short_label: text(memory, entry, layout::IDENTITY_DEF_SHORT_LABEL)?,
        })
    }

    pub fn id(&self) -> &'m [u8] {
        self.id
    }

    pub(crate) fn label(&self) -> &'m [u8] {
        self.label
    }

    pub(crate) fn short_label(&self) -> &'m [u8] {
        self.short_label
    }
}
