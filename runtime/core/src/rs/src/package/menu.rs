//! The DIGIKIT menu (C, `runtime/apps/digikit-menu`) as the package sees it: one entry, `dk_app_settings_rows`, which adds the menu's row to the stock SETTINGS menu. The package artifact
//! links the C object (`patchkit syspkg build`), so the symbol is the menu's own. The host tests link no C: there the entry does nothing (the menu itself is tested on the host with
//! fakes of the runtime, `runtime/platform/ui/host`).

use core::cell::UnsafeCell;
use core::ptr::addr_of;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::ui_task::UiTask;
use dkrt_menu_list::{ApplyRun, Selection};

/// The one pending selection and the one apply run of the menu (the C reaches them as `dkm_selection_get` and `dkm_apply_get`). The UI task alone touches them: the menu's callbacks and its poll.
static SELECTION: UiTask<UnsafeCell<Selection>> = UiTask::new(UnsafeCell::new(Selection::new()));
static APPLY_RUN: UiTask<UnsafeCell<ApplyRun>> = UiTask::new(UnsafeCell::new(ApplyRun::new()));

pub(crate) fn selection() -> *mut Selection {
    SELECTION.get().get()
}

pub(crate) fn apply_run() -> *mut ApplyRun {
    APPLY_RUN.get().get()
}

/// The device address of the selection's array that host directory id `id` stands for: the ticks and the loaded state, read by the tests; `None` for any other id.
fn published_selection(id: u32) -> Option<DevAddr> {
    // SAFETY: a read of the arrays' addresses in the UI task's static; no reference outlives the call
    let selection = unsafe { &*selection() };
    if id == dkrt_sdk::HOST_MENU_TICK {
        Some(DevAddr::of_ptr(selection.ticked_bytes()))
    } else if id == dkrt_sdk::HOST_MENU_LOADED {
        Some(DevAddr::of_ptr(selection.loaded_bytes()))
    } else {
        None
    }
}

/// The statics of the menu that the host tests and tools read (`MENU_*` ids of the host directory, abi.toml): in the package artifact they are the C object's globals, in a host
/// test binary (which links no C) a stand-in byte each, so the directory has an address for every id of this package.
macro_rules! menu_static {
    ($name:ident) => {
        #[cfg(feature = "package-image")]
        extern "C" {
            static $name: u8;
        }
        #[cfg(not(feature = "package-image"))]
        static $name: u8 = 0;
    };
}

macro_rules! menu_statics {
    ($(($id:ident, $name:ident)),* $(,)?) => {
        $(menu_static!($name);)*

        /// The device address of the menu static that host directory id `id` stands for; `None` for any other id. An if chain, not a `match` (a jump table is not ColdFire code).
        #[allow(unused_unsafe)]
        pub(crate) fn published(id: u32) -> Option<DevAddr> {
            $(if id == dkrt_sdk::$id {
                return Some(DevAddr::of_static(unsafe { addr_of!($name) }));
            })*
            published_selection(id)
        }
    };
}

menu_statics! {
    (HOST_MENU_POPUP, DK_POPUP),
    (HOST_MENU_POPUP_TEXT, DK_POPUP_TEXT),
    (HOST_MENU_POPUPS, DK_POPUPS),
    (HOST_MENU_ABOUT, DK_ABOUT),
    (HOST_MENU_ABOUT_N, DK_ABOUT_N),
    (HOST_MENU_MEM, DK_MEM),
    (HOST_MENU_MEM_N, DK_MEM_N),
    (HOST_MENU_LINES, DK_LINES),
    (HOST_MENU_REDRAWS, DK_REDRAWS),
    (HOST_MENU_POLLS, DK_POLLS),
    (HOST_MENU_HEALTH, DK_HEALTH),
    (HOST_MENU_HEALTH_MENU, DK_HEALTH_MENU),
}

#[cfg(feature = "package-image")]
extern "C" {
    /// The menu's hook function: add the DIGIKIT row to the stock menu `settings_menu` (`dk_ui_stock_row`).
    pub(crate) fn dk_app_settings_rows(settings_menu: *mut u8);
}

#[cfg(not(feature = "package-image"))]
pub(crate) unsafe extern "C" fn dk_app_settings_rows(settings_menu: *mut u8) {
    #[cfg(test)]
    tests::ASKED.store(settings_menu as usize, core::sync::atomic::Ordering::SeqCst);
    #[cfg(not(test))]
    let _ = settings_menu;
}

/// What the host tests see of the entry: the menu pointer it was last called with (0: not called since `take`).
#[cfg(test)]
pub(crate) mod tests;
