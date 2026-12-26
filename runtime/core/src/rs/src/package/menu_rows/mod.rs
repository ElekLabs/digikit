//! The rows of the DIGIKIT menu that loaded files declare (`dk_module_menu_row`, `<dk/platform/menu_row.h>`; docs/plans/shortcuts.md 9.7). One file per noun:
//!
//! - `menu_row`: [`MenuRow`], the checked row of one file. Only `MenuRow::parse` makes one.
//! - `menu_row_registry`: [`MenuRowRegistry`], the rows the loader published, in load order, and the one place that opens one as its module.
//! - `device_menu_rows`: the device's registry, the loader's verbs on it and [`DeviceMenuRows`], what the menu asks (`dkrt_menu_list::MenuRows`).
//!
//! The registry belongs to the UI task, as the directory of `bindings` does, and the loader drives it beside the directory: `admit` after placement and before `init`,
//! `publish` when the file goes live, `withdraw` when the load fails or the file goes. A bad row refuses the file, logged as bad bindings are.

mod device_menu_rows;
mod menu_row;
mod menu_row_registry;

#[cfg(test)]
pub(crate) use device_menu_rows::reset;
#[cfg(any(test, feature = "package-image"))]
pub(crate) use device_menu_rows::DeviceMenuRows;
pub(crate) use device_menu_rows::{admit, publish, withdraw, would_admit};
pub(crate) use menu_row::{MenuRow, RowFile, TextAt, EXPORT};
pub(crate) use menu_row_registry::MenuRowRegistry;
