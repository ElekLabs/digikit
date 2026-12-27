//! [`MenuRow`]: a checked view of the `dk_module_menu_row` of one loaded file, in the file's own image (parse, don't validate). The rules are the packer's
//! (`patchkit-module`, `module_menu_row`), read again on the loaded bytes. It copies no text.

use crate::package::bindings::{Reason, Refusal, Table};
use dkheader::{DisplayName, DISPLAY_NAME_BYTES, MENU_ROW_EXPORT};
use dkrt_sdk::menu_row::{
    MENU_ROW_DEF_ARG, MENU_ROW_DEF_BYTES, MENU_ROW_DEF_OPEN, MENU_ROW_DEF_TEXT,
};
use module_tables::{Entry, Fault, LoadedModule, Memory, Relocations};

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
    pub(crate) fn parse<R: Relocations>(
        memory: &LoadedModule<R>,
        exports: &[u8],
        file: RowFile,
    ) -> Result<Option<MenuRow>, Refusal> {
        let Some(at) = memory.export(exports, MENU_ROW_EXPORT) else {
            return Ok(None);
        };
        let refused = |reason| Refusal::of(Table::MenuRow, None, reason);
        let outside = |_: Fault| refused(Reason::OutsideImage);
        let row = Entry::read(memory, at).map_err(outside)?;
        let size = row.size();
        if !(MENU_ROW_DEF_BYTES..=MAX_BYTES).contains(&size) || size % 4 != 0 {
            return Err(refused(Reason::BadStride));
        }
        if !memory.contains(at, size) {
            return Err(refused(Reason::NotWhole));
        }
        let open = row
            .code(memory, MENU_ROW_DEF_OPEN)
            .map_err(outside)?
            .ok_or(refused(Reason::NoOpen))?;
        // the module's own address: handed back to the module, never read here
        let arg = row.pointer(memory, MENU_ROW_DEF_ARG).map_err(outside)?;
        let arg = arg.unwrap_or(0);
        let bad_text = refused(Reason::BadText);
        let to = row.pointer(memory, MENU_ROW_DEF_TEXT).map_err(outside)?;
        let text = match (file, to) {
            (RowFile::Module { at, named: true }, None) => TextAt::Name(at),
            (RowFile::Service, Some(to)) => {
                let text = memory.text(to, TEXT_MAX).map_err(outside)?;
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
