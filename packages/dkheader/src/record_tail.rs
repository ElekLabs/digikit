//! The tail of a module's arena block: `[image | bss | pad | record | pad | part]` (the runtime's `RecordBlock`). One rule for the loader, the fit of the DIGIKIT menu,
//! patchkit and Workbench: where the record and the Workbench settings part start behind `image + bss`, and how many bytes the block takes in all.
//!
//! The sizes are the ColdFire's (`RECORD_BYTES`, `RECORD_UI_BYTES`, `RECORD_ALIGN` of `[limits.format]`; the runtime checks them against its own types at compile time). The
//! runtime's host tests call [`record_tail`] with the host's sizes.

use crate::{RECORD_ALIGN, RECORD_BYTES, RECORD_UI_BYTES};

/// The name of the runtime import that registers Workbench settings (and, by the same prefix, `dk_workbench_register_queries`): a module that imports it gets the part.
pub const UI_IMPORT: &[u8] = b"dk_workbench_register";

/// Does a module that imports `name` (one entry of its ColdFire import table, without the NUL) need the Workbench settings part?
pub fn imports_ui(name: &[u8]) -> bool {
    name.starts_with(UI_IMPORT)
}

/// Where the record and the part lie behind `total` bytes of image and bss, and the bytes of the whole block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordTail {
    /// Offset of the record from the start of the block.
    pub record_at: u32,
    /// Offset of the settings part (0: none).
    pub ui_at: u32,
    /// Bytes the block takes: the payload before the arena rounds it.
    pub bytes: u32,
}

const fn up(n: u32, align: u32) -> u32 {
    n.saturating_add(align - 1) & !(align - 1)
}

/// The tail of a block with `total` bytes of image and bss, for a record of `record` bytes and a part of `ui` bytes (0: none), both aligned to `align`.
pub const fn record_tail(total: u32, record: u32, ui: u32, align: u32) -> RecordTail {
    let record_at = up(total, align);
    let after = record_at.saturating_add(record);
    if ui == 0 {
        return RecordTail {
            record_at,
            ui_at: 0,
            bytes: after,
        };
    }
    let ui_at = up(after, align);
    RecordTail {
        record_at,
        ui_at,
        bytes: ui_at.saturating_add(ui),
    }
}

/// The bytes of the arena block of a module of `total` bytes of image and bss on the ColdFire: what the fit counts (`needs_of`).
pub const fn record_block_bytes(total: u32, ui: bool) -> u32 {
    record_tail(
        total,
        RECORD_BYTES,
        if ui { RECORD_UI_BYTES } else { 0 },
        RECORD_ALIGN,
    )
    .bytes
}

#[cfg(test)]
mod tests;
