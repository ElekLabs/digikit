//! The export by which a file declares its row of the DIGIKIT menu (`<dk/platform/menu_row.h>`). It is data for the runtime to read: no file imports it and `init` does not
//! declare it, so it is no part of what the header's `EXPORTS` hold a service to.
use crate::name_hash;

/// The constant a file defines.
pub const MENU_ROW_SYMBOL: &str = "dk_module_menu_row";
/// The name hash of its `EXPORTS` item.
pub const MENU_ROW_EXPORT: u32 = name_hash(MENU_ROW_SYMBOL);
