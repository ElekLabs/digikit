//! [`Relocations`]: what a loader still has to add to the words of a staged image.

pub trait Relocations {
    /// None left: a placed image.
    const NONE: Self;

    /// How many times the load base is added to the word at image offset `offset`.
    fn bases_at(&self, offset: u32) -> u32;
}
