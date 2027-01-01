//! [`TrackGroup`]: tracks that follow each other and are of one kind.

use super::Kind;

/// Tracks that follow each other and are of one kind: one `[[track]]` entry of a device file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackGroup<'a> {
    kind: Kind,
    count: u8,
    name: &'a str,
    writes: bool,
}

impl<'a> TrackGroup<'a> {
    /// `count` digital tracks, which digikit writes.
    pub const fn digital(count: u8, name: &'a str) -> TrackGroup<'a> {
        TrackGroup {
            kind: Kind::Digital,
            count,
            name,
            writes: true,
        }
    }

    /// `count` analog tracks, which digikit never writes.
    pub const fn analog(count: u8, name: &'a str) -> TrackGroup<'a> {
        TrackGroup {
            kind: Kind::Analog,
            count,
            name,
            writes: false,
        }
    }

    /// The FX track; `writes`: digikit writes it on this device.
    pub const fn fx(name: &'a str, writes: bool) -> TrackGroup<'a> {
        TrackGroup {
            kind: Kind::Fx,
            count: 1,
            name,
            writes,
        }
    }

    pub const fn kind(&self) -> Kind {
        self.kind
    }

    pub const fn count(&self) -> u8 {
        self.count
    }

    /// The name of each track; `{n}` stands for the number a user sees (the first track is 1).
    pub const fn name(&self) -> &'a str {
        self.name
    }

    pub const fn writable(&self) -> bool {
        self.writes
    }
}
