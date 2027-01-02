//! [`Part`]: one part of a track, such as its amplifier.

use super::{Kind, OwnerRange};

/// One part of a track: its stable id (`track.amp`), the kinds of track it is a part of, the owners of its knobs, and whether a
/// track's sound holds their values.
///
/// The id is what the profiler and the Workbench's picture join a part by (next; today error texts read it). The parts of the analog
/// tracks are description (docs/design/device-model.md rule 4): only a safety test reads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part<'a> {
    id: &'a str,
    kinds: &'a [Kind],
    owners: &'a [OwnerRange],
    sound_knobs: bool,
}

impl<'a> Part<'a> {
    pub const fn new(
        id: &'a str,
        kinds: &'a [Kind],
        owners: &'a [OwnerRange],
        sound_knobs: bool,
    ) -> Part<'a> {
        Part {
            id,
            kinds,
            owners,
            sound_knobs,
        }
    }

    pub const fn id(&self) -> &'a str {
        self.id
    }

    pub const fn owners(&self) -> &'a [OwnerRange] {
        self.owners
    }

    /// Whether the part's knobs are knobs of a sound: a track's sound holds their values.
    pub const fn has_sound_knobs(&self) -> bool {
        self.sound_knobs
    }

    /// Whether a track of the kind `kind` has this part.
    pub fn is_on(&self, kind: Kind) -> bool {
        self.kinds.contains(&kind)
    }
}
