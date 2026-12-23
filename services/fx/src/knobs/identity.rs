//! The identity of an effect: what its values belong to.
use super::kit_words::Words;

/// An effect as the values know it: the full 32-bit FNV-1a of `<module id>:<effect id>` and the defaults of its words. Values belong to the key, never to the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) key: u32,
    pub(crate) defaults: Words,
}
