//! [`LoadedModule`]: the reads of one module in the device's memory. A module's tables hold addresses the module itself wrote (a table's first entry, an entry's strings and callbacks), so
//! every read first checks that all the bytes it reads lie inside the image and bss, which the loader placed at `base`. A read that would leave it, or wrap the address space, is a fault:
//! the module is damaged. A word needs an even address, and so does a function.
//!
//! The bytes are the module's own image in the block the loader placed it in (big-endian, as the ColdFire holds them), read in place through the loader's pointer to the block: on the
//! device that pointer is the address `base`, on the host it is the buffer behind the block, so the same code reads both. The block holds the image from the placement until the loader
//! frees it.
//!
//! A module file that is not placed yet is read the same way ([`LoadedModule::staged`]): its image is in the file, its bss reads as 0 and a pointer has the base added as the
//! loader's relocation will add it, so the same reader judges it as judges the placed image. An import is not resolved: a pointer to one stays outside the image, as after a load.

use crate::{Fault, Memory, Relocations};
use core::ptr::NonNull;

/// Bytes of one `EXPORTS` item: u32 name hash, u32 image offset, big-endian.
const EXPORT_BYTES: usize = 8;

/// The base a staged image is read at. Any base gives the same answers; a high one keeps a word that is not relocated outside the image.
const STAGED_BASE: u32 = 0x8000_0000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LoadedModule<R: Relocations> {
    image: *const u8,
    base: u32,
    len: u32,
    /// The bytes at `image`: `len` once placed; the image without its bss in a staged file.
    held: u32,
    /// The relocations still to be applied to a pointer: none once placed.
    unplaced: R,
}

impl<R: Relocations> LoadedModule<R> {
    /// The `len` bytes at `image` (code, data and bss) of a module placed at the device address `base`.
    ///
    /// # Safety
    /// They are readable for as long as the value, or a copy of it, is read.
    pub unsafe fn placed(image: NonNull<u8>, base: u32, len: u32) -> LoadedModule<R> {
        LoadedModule {
            image: image.as_ptr(),
            base,
            len,
            held: len,
            unplaced: R::NONE,
        }
    }

    /// The unplaced image of a staged file: `held` bytes at `image`, `len` bytes with its bss, and the file's `relocations`.
    ///
    /// # Safety
    /// The `held` bytes, and what `relocations` reads, are readable for as long as the value, or a copy of it, is read.
    pub unsafe fn staged(
        image: NonNull<u8>,
        held: u32,
        len: u32,
        relocations: R,
    ) -> LoadedModule<R> {
        LoadedModule {
            image: image.as_ptr(),
            base: STAGED_BASE,
            len,
            held,
            unplaced: relocations,
        }
    }

    /// The address of the export named by `name` (its hash) among the `EXPORTS` items of the header table: an offset from the image, no flag bits.
    pub fn export(&self, exports: &[u8], name: u32) -> Option<u32> {
        exports
            .as_chunks::<EXPORT_BYTES>()
            .0
            .iter()
            .find_map(|item| {
                let word = |at: usize| {
                    u32::from_be_bytes([item[at], item[at + 1], item[at + 2], item[at + 3]])
                };
                (word(0) == name).then(|| self.base.wrapping_add(word(4)))
            })
    }

    /// The image, its device address and its bytes with bss.
    #[cfg(feature = "entries")]
    pub(crate) fn image(&self) -> NonNull<u8> {
        // SAFETY: `placed` and `staged` were given a non-null pointer.
        unsafe { NonNull::new_unchecked(self.image.cast_mut()) }
    }

    #[cfg(feature = "entries")]
    pub(crate) fn base(&self) -> u32 {
        self.base
    }

    #[cfg(feature = "entries")]
    pub(crate) fn len(&self) -> u32 {
        self.len
    }

    /// The bytes held at `image`. A byte of the image past them is bss.
    fn held(&self) -> &[u8] {
        // SAFETY: `placed` and `staged` were given `held` bytes that are readable while this value is read.
        unsafe { core::slice::from_raw_parts(self.image, self.held as usize) }
    }

    /// The `len` bytes at the device address `at` (at least 1) all lie inside the image: their offset in it. No sum can wrap, so none passes the check by wrapping.
    fn offset(&self, at: u32, len: u32) -> Option<usize> {
        let end = at.checked_add(len)?;
        let first = at.checked_sub(self.base)?;
        (len != 0 && end - self.base <= self.len).then_some(first as usize)
    }
}

impl<R: Relocations> Memory for LoadedModule<R> {
    fn contains(&self, at: u32, len: u32) -> bool {
        self.offset(at, len).is_some()
    }

    fn word(&self, at: u32) -> Result<u32, Fault> {
        if at & 1 != 0 {
            return Err(Fault::Outside);
        }
        let o = self.offset(at, 4).ok_or(Fault::Outside)?;
        let held = self.held();
        Ok((o..o + 4).fold(0, |word, i| {
            word << 8 | u32::from(held.get(i).copied().unwrap_or(0))
        }))
    }

    /// Not yet checked: a read through it checks it.
    fn pointer(&self, at: u32) -> Result<Option<u32>, Fault> {
        let word = self.word(at)?;
        let bases = self.unplaced.bases_at(at.wrapping_sub(self.base));
        let address = word.wrapping_add(self.base.wrapping_mul(bases));
        Ok((address != 0).then_some(address))
    }

    /// Read in place. A text that starts in the bss of a staged file is empty, and one that runs into it ends there. Every byte of it, the terminator included, lies inside the image.
    fn text(&self, at: u32, max: usize) -> Result<&[u8], Fault> {
        let o = self.offset(at, 1).ok_or(Fault::Outside)?;
        let rest = self.held().get(o..).unwrap_or(&[]);
        let n = match rest.iter().position(|&b| b == 0) {
            Some(n) => n,
            // the terminator is the first byte of bss
            None if o + rest.len() < self.len as usize => rest.len(),
            None => return Err(Fault::NoEnd),
        };
        rest.get(..n).filter(|_| n <= max).ok_or(Fault::NoEnd)
    }

    fn is_code(&self, at: u32) -> bool {
        at & 1 == 0 && self.contains(at, 1)
    }
}

#[cfg(test)]
mod tests;
