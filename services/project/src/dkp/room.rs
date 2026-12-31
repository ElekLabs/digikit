//! `Room`: how many bytes of the image a write may use. The one rule of the image's size: the module list, the settings and the record part all ask it.
use super::AREA;

/// The bytes a write may fill in the image of `AREA` bytes. A registered part keeps `reserve` bytes for itself, so the module list and the settings stop `reserve` bytes short of `AREA`.
/// The part's own writes use the whole image (`Room::whole`).
///
/// A write that does not grow the image is never refused, so an image that is already past the reserve (a project saved before the part existed) stays whole and can still be edited
/// without growth. Nothing is removed or refused at load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    limit: usize,
}

impl Room {
    /// No reserve: the image up to `AREA` (the behaviour with no part registered).
    pub const fn whole() -> Room {
        Room { limit: AREA }
    }

    /// `reserve` bytes kept free for the part (more than the image holds leaves no room for growth).
    pub const fn keeping(reserve: usize) -> Room {
        Room {
            limit: AREA.saturating_sub(reserve),
        }
    }

    /// Does a write that changes the image from `used` to `new_used` bytes fit? Shrinking and writing the same size always do.
    pub const fn admits(&self, used: usize, new_used: usize) -> bool {
        new_used <= used || new_used <= self.limit
    }

    /// The bytes that are free now (what is left up to `AREA`, whatever the reserve: the part's own view).
    pub const fn free(used: usize) -> usize {
        AREA.saturating_sub(used)
    }
}

#[cfg(test)]
mod tests;
