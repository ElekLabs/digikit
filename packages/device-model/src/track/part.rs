//! [`Part`]: one part of a track, such as its amplifier.

use super::{Kind, OwnerRange};

/// One part of a track: its stable id (`track.amp`), the kinds of track it is a part of, and the owners of its knobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part<'a> {
    id: &'a str,
    kinds: &'a [Kind],
    owners: &'a [OwnerRange],
}

impl<'a> Part<'a> {
    pub const fn new(id: &'a str, kinds: &'a [Kind], owners: &'a [OwnerRange]) -> Part<'a> {
        Part { id, kinds, owners }
    }

    pub const fn id(&self) -> &'a str {
        self.id
    }

    pub const fn owners(&self) -> &'a [OwnerRange] {
        self.owners
    }

    /// Whether a track of the kind `kind` has this part.
    pub fn is_on(&self, kind: Kind) -> bool {
        self.kinds.contains(&kind)
    }
}
