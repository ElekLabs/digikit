//! The device's [`MenuRowRegistry`], the loader's verbs on it and [`DeviceMenuRows`], the registry as the DIGIKIT menu asks for it.

use super::{MenuRow, MenuRowRegistry, RowFile};
use crate::package::bindings::{logged, Refusal, Unplaced};
use core::cell::RefCell;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::ui_task::UiTask;
use dkrt_sdk::module_owner::ModuleOwner;
use module_tables::LoadedModule;

/// The UI task's alone. All zero is empty, so it is `.bss`.
static ROWS: UiTask<RefCell<MenuRowRegistry>> = UiTask::new(RefCell::new(MenuRowRegistry::new()));

/// Check and hold the row of the file in record `rec`, loaded from `path`, whose placed image is `memory`, with the `EXPORTS` items `exports` of its header table. A file
/// with no row is taken. A refusal is logged and returned: the loader refuses the file. The image stays readable until `withdraw(rec)`.
pub(crate) fn admit<C: CoreApi>(
    core: &C,
    rec: usize,
    path: &[u8],
    memory: &LoadedModule<Unplaced>,
    exports: &[u8],
    file: RowFile,
) -> Result<(), Refusal> {
    let held = MenuRow::parse(memory, exports, file).and_then(|row| {
        match (row, ModuleOwner::of_record(rec)) {
            (Some(row), Some(owner)) => {
                ROWS.get()
                    .borrow_mut()
                    .hold(core, owner, dkheader::name_hash_bytes(path), row)
            }
            _ => Ok(()),
        }
    });
    logged(core, rec, held)
}

/// Would `admit` take the row of a file about to replace the one in record `rec`? Asked before anything is taken down, over the file's unplaced image (`memory`). Nothing
/// is held; a refusal is logged as a load's is.
pub(crate) fn would_admit<C: CoreApi>(
    core: &C,
    rec: usize,
    memory: &LoadedModule<Unplaced>,
    exports: &[u8],
    file: RowFile,
) -> Result<(), Refusal> {
    logged(core, rec, MenuRow::parse(memory, exports, file).map(|_| ()))
}

/// The file in record `rec` is live.
pub(crate) fn publish(rec: usize) {
    if let Some(owner) = ModuleOwner::of_record(rec) {
        ROWS.get().borrow_mut().publish(owner)
    }
}

/// The file in record `rec` failed to load or is gone.
pub(crate) fn withdraw(rec: usize) {
    if let Some(owner) = ModuleOwner::of_record(rec) {
        ROWS.get().borrow_mut().withdraw(owner)
    }
}

/// Test only: no row, as when no record is in use.
#[cfg(test)]
pub(crate) fn reset() {
    *ROWS.get().borrow_mut() = MenuRowRegistry::new();
}

#[cfg(any(test, feature = "package-image"))]
mod menu {
    use super::{CoreApi, ROWS};
    use crate::package::core_api::REAL_CORE;
    use crate::package::menu_rows::{MenuRowRegistry, TextAt};
    use dkheader::{DisplayName, DISPLAY_NAME_BYTES};
    use dkrt_menu_list::{MenuRowKey, MenuRows, RowText as Line, ROOT_TEXT_BYTES};

    pub(crate) struct DeviceMenuRows;

    impl MenuRows for DeviceMenuRows {
        fn count(&self) -> usize {
            ROWS.get().borrow().count()
        }

        fn row(&self, i: usize, text: &mut Line<{ ROOT_TEXT_BYTES }>) -> Option<MenuRowKey> {
            let (key, at) = ROWS.get().borrow().row(i)?;
            *text = Line::EMPTY;
            match at {
                TextAt::Name(sel) => {
                    let mut item = [0u8; DISPLAY_NAME_BYTES];
                    let _ = REAL_CORE.header_items(u32::from(sel), dkheader::tag::NAME, &mut item);
                    if let Some(name) = DisplayName::read(&item) {
                        text.out().put(name.text());
                    }
                }
                TextAt::Image { first, len } => {
                    // SAFETY: bytes of the image of a live file, which `parse` found there; the file withdraws its row before its block is freed
                    let bytes = unsafe { core::slice::from_raw_parts(first, usize::from(len)) };
                    if let Ok(name) = core::str::from_utf8(bytes) {
                        text.out().put(name);
                    }
                }
            }
            Some(key)
        }

        fn open(&self, key: MenuRowKey) -> i32 {
            MenuRowRegistry::open(ROWS.get(), &REAL_CORE, key)
        }

        fn revision(&self) -> u32 {
            ROWS.get().borrow().revision()
        }
    }
}
#[cfg(any(test, feature = "package-image"))]
pub(crate) use menu::DeviceMenuRows;
