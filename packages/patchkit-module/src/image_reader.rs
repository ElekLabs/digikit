//! `ImageReader`: the reads of a linked module image at pack time, each with the words of its refusal. `module-tables` reads and checks the image (`PackedImage`); this names what was
//! read. `module_record` (dkm.rs) reads the `dk_module` record through it and `ModuleShortcuts` reads the action and key binding tables.

use crate::error::*;
use module_tables::{Fault, Memory, PackedImage};

/// The image of a module and its relocations (`(image offset, kind)`: kind 0 is base-relative, `1 << 24 | n` an import).
#[derive(Clone, Copy)]
pub(crate) struct ImageReader<'a> {
    image: PackedImage<'a>,
}

/// Longest string the reader returns (an id is far shorter; this bounds a runaway read).
const STRING_MAX: usize = 64;

impl<'a> ImageReader<'a> {
    pub(crate) fn new(image: &'a [u8], relocs: &'a [(u32, u32)]) -> ImageReader<'a> {
        ImageReader {
            image: PackedImage::new(image, relocs),
        }
    }

    /// The image itself, for a read of a table or an entry.
    pub(crate) fn memory(&self) -> &PackedImage<'a> {
        &self.image
    }

    /// The refusal for `fault`, a read of what `what` names.
    pub(crate) fn refusal(fault: Fault, what: &str) -> Error {
        match fault {
            Fault::Pointer => err!("{what} is a pointer: it must be a plain number"),
            Fault::Import => {
                err!("{what} is an import: it must be a function or data of the module")
            }
            Fault::Bare(word) => err!(
                "{what} = {word:#x} is not a pointer of the module (a pointer carries a relocation)"
            ),
            Fault::NotCode(at) => err!("{what} = {at:#x} is outside the loaded image"),
            Fault::NoEnd => err!("{what}: the string has no end within {STRING_MAX} bytes"),
            Fault::Outside => err!("{what} is outside the loaded image"),
        }
    }

    /// The big-endian word at `at`; `what` names it in the refusal.
    pub(crate) fn word(&self, at: u32, what: &str) -> Result<u32> {
        self.image.word(at).map_err(|f| Self::refusal(f, what))
    }

    /// A word that is plain data: no relocation may touch it.
    pub(crate) fn plain(&self, at: u32, what: &str) -> Result<u32> {
        self.image.plain(at).map_err(|f| Self::refusal(f, what))
    }

    /// The image offset a pointer word holds, or `None` for a null word with no relocation. An import, or a nonzero word with no relocation, is refused.
    pub(crate) fn target(&self, at: u32, what: &str) -> Result<Option<u32>> {
        self.image.pointer(at).map_err(|f| Self::refusal(f, what))
    }

    /// The NUL-terminated string a pointer word names (a `.rodata` string: its word has a base-relative relocation to a data section).
    pub(crate) fn string(&self, at: u32, what: &str) -> Result<String> {
        let off = self
            .target(at, what)?
            .ok_or_else(|| err!("{what} is NULL: it must name a string"))?;
        let text = self
            .image
            .text(off, STRING_MAX)
            .map_err(|fault| match fault {
                Fault::Outside => err!("{what} = {off:#x} is outside the loaded image"),
                other => Self::refusal(other, what),
            })?;
        std::str::from_utf8(text)
            .map(String::from)
            .map_err(|_| err!("{what}: the string is not text"))
    }

    /// The image offset of the function a pointer word names; `None` for a null word (a function is an offset below the image's end).
    pub(crate) fn function(&self, at: u32, what: &str) -> Result<Option<u32>> {
        match self.target(at, what)? {
            Some(off) if !self.image.is_code(off) => Err(Self::refusal(Fault::NotCode(off), what)),
            off => Ok(off),
        }
    }
}
