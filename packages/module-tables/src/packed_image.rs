//! [`PackedImage`]: a linked module image and its relocations `(image offset, kind)` (kind 0 is base-relative, anything else an import), as a packer holds it. Addresses are image offsets.
//! The image is code and data: its bss is outside it, so nothing of a table may lie there. A read needs no alignment. A pointer is a word with a relocation, so a bare number is told apart
//! from one.

use crate::{Fault, Memory};

#[derive(Clone, Copy)]
pub struct PackedImage<'a> {
    image: &'a [u8],
    relocs: &'a [(u32, u32)],
}

impl<'a> PackedImage<'a> {
    pub fn new(image: &'a [u8], relocs: &'a [(u32, u32)]) -> PackedImage<'a> {
        PackedImage { image, relocs }
    }

    /// The kind of the relocation of the word at `at`.
    fn relocation(&self, at: u32) -> Option<u32> {
        self.relocs.iter().find(|(o, _)| *o == at).map(|(_, k)| *k)
    }
}

impl Memory for PackedImage<'_> {
    fn contains(&self, at: u32, len: u32) -> bool {
        u64::from(at) + u64::from(len) <= self.image.len() as u64
    }

    fn word(&self, at: u32) -> Result<u32, Fault> {
        let at = at as usize;
        self.image
            .get(at..at.wrapping_add(4))
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or(Fault::Outside)
    }

    fn plain(&self, at: u32) -> Result<u32, Fault> {
        match self.relocation(at) {
            None => self.word(at),
            Some(_) => Err(Fault::Pointer),
        }
    }

    fn pointer(&self, at: u32) -> Result<Option<u32>, Fault> {
        let word = self.word(at)?;
        match self.relocation(at) {
            Some(0) => Ok(Some(word)),
            Some(_) => Err(Fault::Import),
            None if word == 0 => Ok(None),
            None => Err(Fault::Bare(word)),
        }
    }

    fn text(&self, at: u32, max: usize) -> Result<&[u8], Fault> {
        let tail = self.image.get(at as usize..).ok_or(Fault::Outside)?;
        let n = tail
            .iter()
            .take(max + 1)
            .position(|c| *c == 0)
            .ok_or(Fault::NoEnd)?;
        Ok(&tail[..n])
    }

    fn is_code(&self, at: u32) -> bool {
        (at as usize) < self.image.len()
    }
}

#[cfg(test)]
mod tests;
