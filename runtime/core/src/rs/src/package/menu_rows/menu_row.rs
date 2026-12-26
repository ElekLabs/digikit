//! [`MenuRow`]: a checked view of the `dk_module_menu_row` of one loaded file, in the file's own image (parse, don't validate). The rules are the packer's
//! (`patchkit-module`, `module_menu_row`), read again on the loaded bytes. It copies no text.

use crate::package::bindings::module_tables::ModuleMemory;
use crate::package::bindings::{Reason, Refusal, Table};
use dkheader::{name_hash, DisplayName, DISPLAY_NAME_BYTES};
use dkrt_sdk::menu_row::{
    MENU_ROW_DEF_ARG, MENU_ROW_DEF_BYTES, MENU_ROW_DEF_OPEN, MENU_ROW_DEF_TEXT,
};

pub(crate) const EXPORT: u32 = name_hash("dk_module_menu_row");
/// Largest `size` read: a later version appends fields.
const MAX_BYTES: u32 = 256;
/// The most characters of a row's text.
const TEXT_MAX: usize = DISPLAY_NAME_BYTES - 1;

/// What the row's file is, which decides where the row's text comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RowFile {
    /// The content module at selection index `at`; `named`: its header table has the `NAME` entry.
    Module {
        at: u8,
        named: bool,
    },
    Service,
}

/// Where a row's text is. Nothing is copied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TextAt {
    /// The `NAME` entry of the header table kept at this selection index.
    Name(u8),
    /// `len` bytes of a service file's image.
    Image { first: *const u8, len: u8 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct MenuRow {
    /// The function's address in the loaded image.
    pub(super) open: u32,
    pub(super) arg: u32,
    pub(super) text: TextAt,
}

impl MenuRow {
    /// The row of the file in `memory` with the `EXPORTS` items `exports`; `None` when it declares none.
    pub(crate) fn parse(
        memory: &ModuleMemory,
        exports: &[u8],
        file: RowFile,
    ) -> Result<Option<MenuRow>, Refusal> {
        let Some(at) = memory.export(exports, EXPORT) else {
            return Ok(None);
        };
        let refused = |reason| Refusal::of(Table::MenuRow, None, reason);
        let outside = refused(Reason::OutsideImage);
        let size = memory.word(at).ok_or(outside)?;
        if !(MENU_ROW_DEF_BYTES..=MAX_BYTES).contains(&size) || size % 4 != 0 {
            return Err(refused(Reason::BadStride));
        }
        memory.inside(at, size).ok_or(refused(Reason::NotWhole))?;
        let open = memory.pointer(at + MENU_ROW_DEF_OPEN).ok_or(outside)?;
        if open == 0 {
            return Err(refused(Reason::NoOpen));
        }
        if open & 1 != 0 || memory.inside(open, 1).is_none() {
            return Err(outside);
        }
        // the module's own address: handed back to the module, never read here
        let arg = memory.pointer(at + MENU_ROW_DEF_ARG).ok_or(outside)?;
        let bad_text = refused(Reason::BadText);
        let text = match (file, memory.pointer(at + MENU_ROW_DEF_TEXT).ok_or(outside)?) {
            (RowFile::Module { at, named: true }, 0) => TextAt::Name(at),
            (RowFile::Service, to) if to != 0 => {
                let text = memory.text(to, TEXT_MAX).ok_or(outside)?;
                core::str::from_utf8(text)
                    .ok()
                    .and_then(DisplayName::new)
                    .ok_or(bad_text)?;
                TextAt::Image {
                    first: text.as_ptr(),
                    len: text.len() as u8,
                }
            }
            _ => return Err(bad_text),
        };
        Ok(Some(MenuRow { open, arg, text }))
    }
}

#[cfg(test)]
mod tests;
