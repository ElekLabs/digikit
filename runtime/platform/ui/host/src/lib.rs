//! Host fake of `<dk/platform/ui.h>` and the ui calls of `<dk/shared/imports.h>`. The `dk_ui_*` functions below keep a model of menus, the view stack,
//! the open dialog and the toasts. `driver` acts like the user on that model.
//! The model is per thread; `session()` serialises tests, because the C code under test has statics.
pub mod driver;
pub mod modules_view;
// the real dk_focus glue behind the chooser view (tests/c/chooser_driver.c runs the picker over it): linked for its C symbols
use dkrt_focus_host as _;

mod browser_heap;
mod caps;
mod dialog;
mod key_capture;
mod limits;
mod menu;
mod menu_desc;
mod model;
mod text_hook;
mod tick;
mod toast;
mod ui_token;
mod views_pool;

pub use browser_heap::with_menu_rows;
pub use caps::*;
pub use dialog::*;
pub use limits::*;
pub use menu::*;
pub use menu_desc::*;
pub use model::*;
pub use tick::*;
pub use toast::*;
pub use ui_token::*;
