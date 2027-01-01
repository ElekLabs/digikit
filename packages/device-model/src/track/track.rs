//! [`Track`]: one track of a device.

use super::{TrackGroup, Kind};
use core::fmt;

/// One track. `Display` writes its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track<'a> {
    number: u8,
    group: TrackGroup<'a>,
}

impl<'a> Track<'a> {
    pub(super) const fn new(number: u8, group: TrackGroup<'a>) -> Track<'a> {
        Track { number, group }
    }

    /// The number the firmware's functions take (the first track is 0).
    pub const fn number(&self) -> u8 {
        self.number
    }

    pub const fn kind(&self) -> Kind {
        self.group.kind()
    }

    /// Whether digikit may write the track.
    pub const fn writable(&self) -> bool {
        self.group.writable()
    }
}

impl fmt::Display for Track<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.group.name().split_once("{n}") {
            Some((before, after)) => write!(f, "{before}{}{after}", u16::from(self.number) + 1),
            None => f.write_str(self.group.name()),
        }
    }
}
