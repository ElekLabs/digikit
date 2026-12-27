//! `ImageReader`: the words of a linked module image and what its relocations say about them. The one place that decides what a pointer word of const data must be: a
//! string or a function of the module (a base-relative relocation puts its image offset in the word), never an import and never a bare number. `module_record` (dkm.rs) reads
//! the `dk_module` record through it and `ModuleShortcuts` reads the action and key binding tables.

use crate::error::*;

/// The image of a module and its relocations (`(image offset, kind)`: kind 0 is base-relative, `1 << 24 | n` an import).
#[derive(Clone, Copy)]
pub(crate) struct ImageReader<'a> {
    image: &'a [u8],
    relocs: &'a [(u32, u32)],
}

/// Longest string the reader returns (an id is far shorter; this bounds a runaway read).
const STRING_MAX: usize = 64;

impl<'a> ImageReader<'a> {
    pub(crate) fn new(image: &'a [u8], relocs: &'a [(u32, u32)]) -> ImageReader<'a> {
        ImageReader { image, relocs }
    }

    /// The big-endian word at `at`; `what` names it in the refusal.
    pub(crate) fn word(&self, at: u32, what: &str) -> Result<u32> {
        let at = at as usize;
        self.image
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
            .ok_or_else(|| err!("{what} is outside the loaded image"))
    }

    /// The byte at `at`.
    pub(crate) fn byte(&self, at: u32, what: &str) -> Result<u8> {
        self.image
            .get(at as usize)
            .copied()
            .ok_or_else(|| err!("{what} is outside the loaded image"))
    }

    /// The big-endian half word at `at`.
    pub(crate) fn half(&self, at: u32, what: &str) -> Result<u16> {
        let at = at as usize;
        self.image
            .get(at..at + 2)
            .map(|b| u16::from_be_bytes(b.try_into().unwrap()))
            .ok_or_else(|| err!("{what} is outside the loaded image"))
    }

    fn reloc(&self, at: u32) -> Option<u32> {
        self.relocs.iter().find(|(o, _)| *o == at).map(|(_, k)| *k)
    }

    /// A word that is plain data: no relocation may touch it.
    pub(crate) fn plain(&self, at: u32, what: &str) -> Result<u32> {
        match self.reloc(at) {
            None => self.word(at, what),
            Some(_) => Err(err!("{what} is a pointer: it must be a plain number")),
        }
    }

    /// The image offset a pointer word holds, or `None` for a null word with no relocation. An import, or a nonzero word with no relocation, is refused.
    pub(crate) fn target(&self, at: u32, what: &str) -> Result<Option<u32>> {
        let word = self.word(at, what)?;
        match self.reloc(at) {
            Some(0) => Ok(Some(word)),
            Some(_) => Err(err!(
                "{what} is an import: it must be a function or data of the module"
            )),
            None if word == 0 => Ok(None),
            None => Err(err!(
                "{what} = {word:#x} is not a pointer of the module (a pointer carries a relocation)"
            )),
        }
    }

    /// The NUL-terminated string a pointer word names (a `.rodata` string: its word has a base-relative relocation to a data section).
    pub(crate) fn string(&self, at: u32, what: &str) -> Result<String> {
        let off =
            self.target(at, what)?
                .ok_or_else(|| err!("{what} is NULL: it must name a string"))? as usize;
        let tail = self
            .image
            .get(off..)
            .ok_or_else(|| err!("{what} = {off:#x} is outside the loaded image"))?;
        let n = tail
            .iter()
            .take(STRING_MAX + 1)
            .position(|c| *c == 0)
            .ok_or_else(|| err!("{what}: the string has no end within {STRING_MAX} bytes"))?;
        std::str::from_utf8(&tail[..n])
            .map(String::from)
            .map_err(|_| err!("{what}: the string is not text"))
    }

    /// The image offset of the function a pointer word names; `None` for a null word (a function is an offset below the image's end).
    pub(crate) fn function(&self, at: u32, what: &str) -> Result<Option<u32>> {
        match self.target(at, what)? {
            Some(off) if (off as usize) < self.image.len() => Ok(Some(off)),
            Some(off) => Err(err!("{what} = {off:#x} is outside the loaded image")),
            None => Ok(None),
        }
    }

    /// Whether a pointer word is set (the argument of a callback: any module address, including its bss).
    pub(crate) fn pointer(&self, at: u32, what: &str) -> Result<Option<u32>> {
        self.target(at, what)
    }

    pub(crate) fn len(&self) -> usize {
        self.image.len()
    }
}
