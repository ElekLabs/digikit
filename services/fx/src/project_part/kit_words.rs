//! The words of the effect rows in the kits' arrays, as the rules read and write them.
use crate::image::WORDS;

/// Kits of a project (0 to 127). Kit `PROJECT_KITS` is the scratch kit: it gets values like the others and is never saved.
pub(crate) const PROJECT_KITS: usize = 128;
/// Kits that hold values: the project's and the scratch kit.
pub(crate) const ALL_KITS: usize = PROJECT_KITS + 1;

/// The raw values of the effect rows in all kits. A word that the effect of the row does not have reads 0 and ignores a write (its default is 0 too), so a rule treats all `WORDS` alike.
pub(crate) trait KitWords {
    /// Word `word` (0 to `WORDS - 1`) of effect row `row` in kit `kit` (0 to `ALL_KITS - 1`).
    fn get(&self, kit: usize, row: usize, word: usize) -> u16;
    fn set(&mut self, kit: usize, row: usize, word: usize, value: u16);
}

/// The values of one effect: its defaults, which are also what a kit that holds nothing of it gets.
pub(crate) type Words = [u16; WORDS];
