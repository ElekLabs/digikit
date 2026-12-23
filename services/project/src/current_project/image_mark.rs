//! Which image of the current project a fact was taken at.

/// The image of the current project at one moment: which install it came from and how many puts it had then. Two marks are equal exactly when no install and no put came between.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ImageMark {
    epoch: u32,
    generation: u32,
}

impl ImageMark {
    pub(super) fn new(epoch: u32, generation: u32) -> ImageMark {
        ImageMark { epoch, generation }
    }
}
