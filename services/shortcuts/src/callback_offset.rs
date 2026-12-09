//! `CallbackOffset`: where a module's callback sits in its image, as a SHORTCUT record holds it. The record keeps the offset from the image base plus one, 0 for no callback, because
//! the first function of a module sits at offset 0 and an address of the loaded module is not valid after a reload. The plus one is here and nowhere else.
use dkrt_abi::core_api::ModuleFn;

/// A callback's place in the record: the word of the `on` or `off` field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CallbackOffset(u32);

impl CallbackOffset {
    /// No callback.
    pub const NONE: CallbackOffset = CallbackOffset(0);

    /// The word as the record holds it (read back by `decode`).
    pub fn decode(word: u32) -> CallbackOffset {
        CallbackOffset(word)
    }

    /// The offset of the callback at `address` in the image at `base`; `NONE` for address 0.
    pub fn encode(address: usize, base: u32) -> CallbackOffset {
        if address == 0 {
            CallbackOffset::NONE
        } else {
            CallbackOffset((address as u32).wrapping_sub(base).wrapping_add(1))
        }
    }

    /// The word to write into the record.
    pub fn word(self) -> u32 {
        self.0
    }

    /// Is there a callback?
    pub fn is_some(self) -> bool {
        self.0 != 0
    }

    /// Does the callback start outside an image of `image_size` bytes?
    pub fn outside(self, image_size: u32) -> bool {
        self.0 > image_size
    }

    /// The callback of the module image at `base`; `None` for no callback.
    ///
    /// # Safety
    /// The offset was checked against the size of the image at `base`, which is loaded.
    pub unsafe fn function(self, base: u32) -> Option<ModuleFn> {
        if self.0 == 0 {
            None
        } else {
            Some(core::mem::transmute::<usize, ModuleFn>(
                base.wrapping_add(self.0 - 1) as usize,
            ))
        }
    }
}

#[cfg(test)]
mod tests;
