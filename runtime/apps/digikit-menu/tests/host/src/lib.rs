//! The DIGIKIT menu on the host: the fake `<dk/platform/ui.h>` of dkui-host, the fake view's rows and the menu's module rows.
pub mod modules_view;

mod browser_heap;

pub use browser_heap::with_menu_rows;
pub use dkui_host::*;
