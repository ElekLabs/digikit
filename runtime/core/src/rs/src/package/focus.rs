//! The `dk_focus_*` imports (sdk/include/dk/ui/controls/focus.h): the dkcontrols focus chain behind the C glue of `dkrt-focus`, served to the modules that name them. The behaviour and its tests are
//! the `dkrt-focus` crate; this file is the resident host it runs over (the block clock, the device, the log) and the one place the functions are defined.

use crate::package::imports;
use crate::package::resident::{dlog, imports as resident_imports, platform};
use dkrt_sdk::api::DkTimeBlocksFn;

/// The world of the glue on the device: the resident table's clock, the device id and the warning event of a refusal.
struct ResidentHost;

impl dkrt_focus::Host for ResidentHost {
    fn now(&self) -> u32 {
        // SAFETY: the row of the resident table is `dk_time_blocks`, the function the modules call
        let blocks: DkTimeBlocksFn =
            unsafe { dkrt_abi::dev_fn!(resident_imports::rows().dk_time_blocks) };
        unsafe { blocks() }
    }

    fn device(&self) -> u32 {
        platform::device()
    }

    fn set_view_chords(&self, view: *mut u8, chords: *const u8, count: u32, modal: bool) -> i32 {
        // SAFETY: the pool keeps the pointer, and a `CHORDS` list is static
        unsafe { imports::ui_view_set_chords(view, chords, count, u32::from(modal)) }
    }

    fn refused(&self, what: &'static str, value: u32) {
        let mut name = [0u8; 16];
        let text = what.as_bytes();
        let n = text.len().min(name.len() - 1);
        name[..n].copy_from_slice(&text[..n]);
        // SAFETY: the log of the resident core
        unsafe { dlog::warn(&name, value) }
    }
}

// the menu and the list's draw (package C) call `dk_focus_list_shown` and the verbs by name, so the package build keeps their symbols
dkrt_focus::c_api!(ResidentHost, cfg_attr(feature = "package-image", no_mangle));
