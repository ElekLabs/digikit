//! [`Tracks`]: the tracks of a device, numbered in the order of their groups.

use super::{Kind, Track, TrackGroup};

/// The most groups of tracks a device has.
pub const MAX_GROUPS: usize = 4;

/// Why a list of groups is not the tracks of a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TracksError {
    /// More than [`MAX_GROUPS`] groups, or more tracks than a byte counts.
    TooMany,
    /// A group holds no track.
    Empty,
    /// The FX track is not the last one, or there are two.
    FxNotLast,
}

/// The tracks of one device. Their numbers follow the order of the groups; the FX track comes after the tracks with a sound.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tracks<'a> {
    groups: [Option<TrackGroup<'a>>; MAX_GROUPS],
}

impl<'a> Tracks<'a> {
    pub fn build(groups: &[TrackGroup<'a>]) -> Result<Tracks<'a>, TracksError> {
        if groups.len() > MAX_GROUPS {
            return Err(TracksError::TooMany);
        }
        let mut all = [None; MAX_GROUPS];
        let mut total = 0u8;
        for (i, g) in groups.iter().enumerate() {
            if g.count() == 0 {
                return Err(TracksError::Empty);
            }
            if g.kind() == Kind::Fx && i + 1 != groups.len() {
                return Err(TracksError::FxNotLast);
            }
            total = total.checked_add(g.count()).ok_or(TracksError::TooMany)?;
            all[i] = Some(*g);
        }
        Ok(Tracks { groups: all })
    }

    pub fn groups(&self) -> impl Iterator<Item = &TrackGroup<'a>> {
        self.groups.iter().flatten()
    }

    /// The track with the number `n`. Numbers count from 0, as the firmware's functions take them; the name of a track counts from 1.
    pub fn track(&self, n: u8) -> Option<Track<'a>> {
        let mut first = 0u8;
        for g in self.groups() {
            if n < first + g.count() {
                return Some(Track::new(n, *g));
            }
            first += g.count();
        }
        None
    }

    /// Every track, in the order of the numbers.
    pub fn all(&self) -> impl Iterator<Item = Track<'a>> + '_ {
        (0..=u8::MAX).map_while(|n| self.track(n))
    }

    /// How many tracks are of the kind `kind`.
    pub fn count_of(&self, kind: Kind) -> u8 {
        self.groups()
            .filter(|g| g.kind() == kind)
            .map(TrackGroup::count)
            .sum()
    }
}

#[cfg(test)]
mod tests;
