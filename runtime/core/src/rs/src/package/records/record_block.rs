//! The layout of one module's arena block: `[image | bss | pad | ModuleRecord | pad | settings part]`. The block starts at the image, so its address is the module's base and every
//! `free(base)` and range check is the one of a block without the tail. Pure arithmetic over a [`Block`]; the rule itself is `dkheader::record_tail`, the one the host fit counts with.

use super::module_record::{ImagelessRecord, ModuleRecord};
use crate::package::loader::Block;

/// What a block holds behind the image and bss of a module: the record, and the Workbench settings part when the file imports `dk_workbench_register`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RecordBlock {
    tail: dkheader::RecordTail,
    image: u32,
    ui: u32,
}

/// Where a laid block's record and part are (device addresses are the block's, offsets by `RecordBlock`).
pub(crate) struct Laid {
    pub(crate) record: *mut ModuleRecord,
    pub(crate) ui: *mut u8,
}

impl RecordBlock {
    /// The layout behind `total` bytes of image and bss. `ui`: the (size, alignment) of the settings part, or `None` for a module that registers none.
    pub(crate) const fn new(total: u32, ui: Option<(usize, usize)>) -> RecordBlock {
        let ui_bytes = match ui {
            Some((size, _)) => size as u32,
            None => 0,
        };
        let align = if core::mem::align_of::<ModuleRecord>() > 2 {
            core::mem::align_of::<ModuleRecord>()
        } else {
            2
        } as u32;
        RecordBlock {
            tail: dkheader::record_tail(
                total,
                core::mem::size_of::<ModuleRecord>() as u32,
                ui_bytes,
                align,
            ),
            image: total,
            ui: ui_bytes,
        }
    }

    /// The block of an image-less record (a module that did not load): the record and its `Refusal`, no image, no settings part.
    pub(crate) const fn imageless() -> RecordBlock {
        RecordBlock {
            tail: dkheader::record_tail(0, ImagelessRecord::BYTES, 0, 2),
            image: 0,
            ui: 0,
        }
    }

    /// The bytes to ask the arena for.
    pub(crate) const fn bytes(self) -> u32 {
        self.tail.bytes
    }

    /// The image and bss bytes in front of the record: the module's `size`.
    pub(crate) const fn image_bytes(self) -> u32 {
        self.image
    }

    /// Does the block hold a settings part?
    pub(crate) const fn has_ui(self) -> bool {
        self.ui != 0
    }

    /// Offset of the settings part from the record (0: none).
    pub(crate) const fn ui_from_record(self) -> u16 {
        if self.ui == 0 {
            0
        } else {
            (self.tail.ui_at - self.tail.record_at) as u16
        }
    }

    /// The record and part addresses in block `blk`.
    ///
    /// # Safety
    /// `blk` holds `self.bytes()` bytes.
    pub(crate) unsafe fn lay(self, blk: Block) -> Laid {
        Laid {
            record: blk.ptr.add(self.tail.record_at as usize) as *mut ModuleRecord,
            ui: if self.ui == 0 {
                core::ptr::null_mut()
            } else {
                blk.ptr.add(self.tail.ui_at as usize)
            },
        }
    }
}

#[cfg(test)]
mod tests;
