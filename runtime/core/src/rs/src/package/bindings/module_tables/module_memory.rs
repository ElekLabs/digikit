//! `ModuleMemory`: the reads of one module's loaded image, the only place that reads module bytes. A module's tables hold addresses the module itself wrote (a table's
//! first entry, an entry's strings and callbacks), so every read first checks that all the bytes it reads lie inside the image and bss, which the loader placed at `base`. A read that would
//! leave it, or wrap the address space, is `None`: the module is damaged.
//!
//! The bytes are the module's own image in the arena block the loader placed it in (big-endian, as the ColdFire holds them), read in place through the loader's pointer to the block: on the
//! device that pointer is the address `base`, on the host it is the buffer behind the block, so the same code reads both. The block holds the image from the placement until the loader
//! frees it.
//!
//! A module file that is not placed yet is read the same way (`ModuleMemory::staged`): its image is in the file, its bss reads as 0 and a pointer has the base added as the
//! loader's relocation will add it, so the same parse judges it as judges the placed image. An import is not resolved: a pointer to one stays outside the image, as after a load.

use core::ptr::NonNull;
use dkrt_abi::image::{BaseRelocations, Head};

/// Bytes of one `EXPORTS` item: u32 name hash, u32 image offset, big-endian.
const EXPORT_BYTES: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::package) struct ModuleMemory {
    image: *const u8,
    base: u32,
    len: u32,
    /// The bytes at `image`: `len` once placed; the image without its bss in a staged file.
    held: u32,
    /// The relocations still to be applied to a pointer: none once placed.
    unplaced: BaseRelocations,
}

/// The base a staged image is read at. Any base gives the same answers; a high one keeps a word that is not relocated outside the image.
const STAGED_BASE: u32 = 0x8000_0000;

impl ModuleMemory {
    /// The `len` bytes at `image` (code, data and bss) of a module placed at the device address `base`.
    ///
    /// # Safety
    /// They are readable for as long as the value, or a copy of it, is read.
    pub(in crate::package) unsafe fn of(image: NonNull<u8>, base: u32, len: u32) -> ModuleMemory {
        ModuleMemory {
            image: image.as_ptr(),
            base,
            len,
            held: len,
            unplaced: BaseRelocations::NONE,
        }
    }

    /// The unplaced image of a staged file: `held` bytes at `image`, `len` bytes with its bss, and the file's `relocations`.
    ///
    /// # Safety
    /// The `held` bytes and the relocation table are readable for as long as the value, or a copy of it, is read.
    pub(in crate::package) unsafe fn staged(
        image: NonNull<u8>,
        held: u32,
        len: u32,
        relocations: BaseRelocations,
    ) -> ModuleMemory {
        ModuleMemory {
            image: image.as_ptr(),
            base: STAGED_BASE,
            len,
            held,
            unplaced: relocations,
        }
    }

    /// `staged` of the module file at `file` with the header `head`.
    ///
    /// # Safety
    /// `head` and `sections` of `dkrt_abi::image` accepted the file, which stays readable for as long as the value, or a copy of it, is used.
    pub(in crate::package) unsafe fn staged_file(file: *const u8, head: &Head) -> ModuleMemory {
        let image = NonNull::new_unchecked(file.add(head.image_off as usize) as *mut u8);
        ModuleMemory::staged(
            image,
            head.image_size,
            head.image_size + head.bss,
            BaseRelocations::of(file, head),
        )
    }

    /// The bytes held at `image`. A byte of the image past them is bss.
    fn held(&self) -> &[u8] {
        // SAFETY: `of` and `staged` were given `held` bytes that are readable while this value is read.
        unsafe { core::slice::from_raw_parts(self.image, self.held as usize) }
    }

    /// The `len` bytes at the device address `at` (at least 1) all lie inside the image: their offset in it. No sum can wrap, so none passes the check by wrapping.
    fn offset(&self, at: u32, len: u32) -> Option<usize> {
        let end = at.checked_add(len)?;
        let first = at.checked_sub(self.base)?;
        (len != 0 && end - self.base <= self.len).then_some(first as usize)
    }

    /// Do the `len` bytes at `at` lie inside the image?
    pub(in crate::package) fn inside(&self, at: u32, len: u32) -> Option<()> {
        self.offset(at, len).map(|_| ())
    }

    /// Can `at` be called: an even address inside the image? The one rule for every function a module's tables and menu row name. A module file does not say where its
    /// code ends, so data and bss pass too; `patchkit pack` holds the menu row's function to the code.
    pub(in crate::package) fn callable(&self, at: u32) -> bool {
        at & 1 == 0 && self.inside(at, 1).is_some()
    }

    /// The word at the even address `at`.
    pub(in crate::package) fn word(&self, at: u32) -> Option<u32> {
        if at & 1 != 0 {
            return None;
        }
        let o = self.offset(at, 4)?;
        let held = self.held();
        Some((o..o + 4).fold(0, |word, i| {
            word << 8 | u32::from(held.get(i).copied().unwrap_or(0))
        }))
    }

    /// The address held at the even address `at`: not yet checked, so a read through it checks it.
    pub(in crate::package) fn pointer(&self, at: u32) -> Option<u32> {
        let word = self.word(at)?;
        let bases = self.unplaced.bases_at(at.wrapping_sub(self.base));
        Some(word.wrapping_add(self.base.wrapping_mul(bases)))
    }

    /// The NUL terminated text at `at`, at most `max` characters, read in place (a text that starts in the bss of a staged file is empty, and one that runs into it ends
    /// there). Every byte of it, the terminator included, lies inside the image; a text with no end within `max` characters, or that reaches the end of the image
    /// without one, is `None`.
    pub(in crate::package) fn text(&self, at: u32, max: usize) -> Option<&[u8]> {
        let o = self.offset(at, 1)?;
        let rest = self.held().get(o..).unwrap_or(&[]);
        let n = match rest.iter().position(|&b| b == 0) {
            Some(n) => n,
            // the terminator is the first byte of bss
            None if o + rest.len() < self.len as usize => rest.len(),
            None => return None,
        };
        rest.get(..n).filter(|_| n <= max)
    }

    /// The address in the loaded image of the export named by `name` (its hash) among the `EXPORTS` items of the header table: an offset from the image, no flag bits.
    pub(in crate::package) fn export(&self, exports: &[u8], name: u32) -> Option<u32> {
        exports.chunks_exact(EXPORT_BYTES).find_map(|item| {
            let word = |at: usize| {
                u32::from_be_bytes([item[at], item[at + 1], item[at + 2], item[at + 3]])
            };
            (word(0) == name).then(|| self.base.wrapping_add(word(4)))
        })
    }
}

#[cfg(test)]
mod tests;
