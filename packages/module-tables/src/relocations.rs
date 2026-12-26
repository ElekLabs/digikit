//! [`Relocations`]: what a loader still has to add to the words of a staged image.

pub trait Relocations {
    /// None left: a placed image.
    const NONE: Self;

    /// How many times the load base is added to the word at image offset `offset`.
    fn bases_at(&self, offset: u32) -> u32;
}

/// The relocations of a placed image: none are left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Placed;

impl Relocations for Placed {
    const NONE: Placed = Placed;

    fn bases_at(&self, _offset: u32) -> u32 {
        0
    }
}
