//! The one owner of "which track's playhead the voices publish": one word per block carries one track, so the page that shows a track says which.
use super::TRACKS;

/// The selected track, or none. Selecting the same track again, or clearing when none is selected, changes nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Selection {
    track: Option<u32>,
}

impl Selection {
    pub const fn new() -> Self {
        Selection { track: None }
    }

    /// Publish the playhead of `track`. Returns whether the selection changed; a track past `TRACKS` is refused (false, nothing changes).
    pub fn select(&mut self, track: u32) -> bool {
        if track >= TRACKS || self.track == Some(track) {
            return false;
        }
        self.track = Some(track);
        true
    }

    /// Publish nothing. Returns whether the selection changed.
    pub fn clear(&mut self) -> bool {
        self.track.take().is_some()
    }

    pub fn selected(&self) -> Option<u32> {
        self.track
    }

    /// The word the audio hosts are told: the track + 1, 0 when none is selected (no voice publishes).
    pub fn wire(&self) -> u32 {
        match self.track {
            Some(t) => t + 1,
            None => 0,
        }
    }
}
