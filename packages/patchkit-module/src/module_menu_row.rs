//! [`MenuRowDecl`]: the `dk_module_menu_row` of a file (sdk/include/dk/platform/menu_row.h; docs/plans/shortcuts.md 9.7), read from the built image at pack time and checked.
//! A content module's row has no text (the menu shows its `[module] name`); a service file has none in its header, so its row gives the text. The runtime checks the same
//! again at load and reads the row through the file's `EXPORTS` item.

use crate::error::*;
use crate::image_reader::ImageReader;
use dkrt_sdk::menu_row::{
    MENU_ROW_DEF_ARG, MENU_ROW_DEF_BYTES, MENU_ROW_DEF_OPEN, MENU_ROW_DEF_TEXT,
};

/// The constant a file defines, and the name its `EXPORTS` item hashes.
pub const SYMBOL: &str = "dk_module_menu_row";
/// Largest `size` read: a later version appends fields.
const MAX_BYTES: u32 = 256;

/// What the row's file is, which decides where the row's text comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFile {
    /// A content module; `named`: its file carries the `[module] name`.
    Module { named: bool },
    Service,
}

/// The checked row: where it is in the image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRowDecl {
    at: u32,
}

impl MenuRowDecl {
    /// The row of the image, `None` for a file that defines none. `symbol` gives the image offset of a symbol and `is_code` says whether an offset is in the code.
    pub fn extract(
        image: &[u8],
        relocs: &[(u32, u32)],
        symbol: &dyn Fn(&str) -> Result<Option<u32>>,
        is_code: &dyn Fn(u32) -> bool,
        file: RowFile,
    ) -> Result<Option<MenuRowDecl>> {
        let Some(at) = symbol(SYMBOL)? else {
            return Ok(None);
        };
        let r = ImageReader::new(image, relocs);
        let size = r.plain(at, &format!("{SYMBOL}.size"))?;
        if !(MENU_ROW_DEF_BYTES..=MAX_BYTES).contains(&size)
            || size % 4 != 0
            || u64::from(at) + u64::from(size) > r.len() as u64
        {
            return Err(err!(
                "{SYMBOL}.size = {size}: write `.size = sizeof(dk_menu_row_def)`"
            ));
        }
        let open = r
            .function(at + MENU_ROW_DEF_OPEN, &format!("{SYMBOL}.open"))?
            .ok_or_else(|| err!("{SYMBOL}.open is NULL: name the function that opens the page"))?;
        if open % 2 != 0 || !is_code(open) {
            return Err(err!(
                "{SYMBOL}.open does not point to a function of this file"
            ));
        }
        r.pointer(at + MENU_ROW_DEF_ARG, &format!("{SYMBOL}.arg"))?;
        let what = format!("{SYMBOL}.text");
        let text = match r.target(at + MENU_ROW_DEF_TEXT, &what)? {
            Some(_) => Some(r.string(at + MENU_ROW_DEF_TEXT, &what)?),
            None => None,
        };
        match (file, text) {
            (RowFile::Module { named: true }, None) => {}
            (RowFile::Module { named: false }, None) => {
                return Err(err!(
                    "{SYMBOL}: the row shows the name of the module: give it a `[module] name`"
                ));
            }
            (RowFile::Module { .. }, Some(_)) => {
                return Err(err!(
                    "{SYMBOL}.text: remove it; a module's row shows its `[module] name`, only a service file gives a text"
                ));
            }
            (RowFile::Service, None) => {
                return Err(err!(
                    "{SYMBOL}.text is NULL: a service file has no `name` in its header, so its row needs a text"
                ));
            }
            (RowFile::Service, Some(text)) => {
                if dkheader::DisplayName::new(&text).is_none() {
                    return Err(err!(
                        "{SYMBOL}.text {text:?}: 1 to {} characters from space to tilde",
                        dkheader::DISPLAY_NAME_BYTES - 1
                    ));
                }
            }
        }
        Ok(Some(MenuRowDecl { at }))
    }

    /// The `EXPORTS` item of the row: (name hash, image offset).
    pub fn export(&self) -> (u32, u32) {
        (dkheader::name_hash(SYMBOL), self.at)
    }
}

#[cfg(test)]
mod tests;
