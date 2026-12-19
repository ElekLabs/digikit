//! The C boundary of the browser (`runtime/apps/digikit-menu/src/dkm_browser.h` declares it): plain functions over a [`Browser`] that C holds as an opaque pointer, and [`export_c_api!`],
//! which defines the `dkm_*` symbols over the allocator of the one place that links it (the system package: the module arena; the host test: the C heap).

use crate::{Browser, Category, ModuleEntry, Pending};
use core::mem::size_of;
use dkcontrols::{Control, ControlEvent, EventFlags, ListAction};
use dkrt_sdk::keys;

#[cfg(test)]
mod tests;

/// One module as C gives it (`dkm_entry` of the header). The text is not copied: `id` and `name` stay valid until the next rebuild or the close.
#[repr(C)]
pub struct CEntry {
    pub id: *const u8,
    pub id_len: u32,
    pub name: *const u8,
    pub name_len: u32,
    /// A declared `module_category` value; one that is not declared shows as the category of no group.
    pub category: u8,
    pub loaded: u8,
    /// 0 none, 1 a load is pending, 2 an unload is pending.
    pub pending: u8,
    pub unmet: u8,
    pub too_big: u8,
}

/// The text of `len` bytes at `p`, or empty when it is not text.
unsafe fn text<'a>(p: *const u8, len: u32) -> &'a str {
    if p.is_null() {
        return "";
    }
    core::str::from_utf8(core::slice::from_raw_parts(p, len as usize)).unwrap_or("")
}

impl CEntry {
    unsafe fn entry(&self) -> ModuleEntry<'static> {
        let mut e = ModuleEntry::new(
            text(self.id, self.id_len),
            text(self.name, self.name_len),
            Category::of(self.category).unwrap_or(Category::OTHER),
        );
        e.loaded = self.loaded != 0;
        e.pending = match self.pending {
            1 => Pending::Load,
            2 => Pending::Unload,
            _ => Pending::None,
        };
        e.unmet = self.unmet != 0;
        e.too_big = self.too_big != 0;
        e
    }
}

/// A new browser in memory from `alloc` (`NULL` when it gives none).
///
/// # Safety
/// `alloc` returns `n` writable bytes aligned for a `Browser`, or null.
pub unsafe fn open(alloc: unsafe fn(u32) -> *mut u8) -> *mut Browser {
    let p = alloc(size_of::<Browser>() as u32) as *mut Browser;
    if !p.is_null() {
        Browser::init(p);
    }
    p
}

/// Gives the browser's memory back to `free`. A null browser does nothing.
///
/// # Safety
/// `b` is null or came from [`open`] with the matching allocator and is not used again.
pub unsafe fn close(b: *mut Browser, free: unsafe fn(*mut u8)) {
    if !b.is_null() {
        free(b as *mut u8);
    }
}

/// Replaces the entries with the `n` at `entries`.
///
/// # Safety
/// `b` is a live browser; `entries` points at `n` entries whose text stays valid until the next rebuild or the close.
pub unsafe fn rebuild(b: *mut Browser, entries: *const CEntry, n: u32) {
    (*b).rebuild_with(n as usize, |i| (*entries.add(i)).entry());
}

/// What the list did with an input event, as `dkm_browser_input` answers (`DKM_INPUT_*` of the header: the one place that names the values; a test compares).
pub mod input_result {
    pub const UNHANDLED: u32 = 0;
    pub const CONSUMED: u32 = 1;
    pub const MOVED: u32 = 2;
    pub const PICKED: u32 = 3;
    pub const BACK: u32 = 4;
}

/// The logical keys of `sdk/include/dk/shared/keys.h` that the list uses. A table, not a `match`: a dense match compiles to a jump table in the code section, which the ColdFire image check refuses.
const KEYS: [(u32, Control); 7] = [
    (keys::YES, Control::Yes),
    (keys::UP, Control::Up),
    (keys::NO, Control::No),
    (keys::LEFT, Control::Left),
    (keys::DOWN, Control::Down),
    (keys::RIGHT, Control::Right),
    (keys::FUNC, Control::Func),
];

fn control_of_key(key: u32) -> Control {
    KEYS.iter()
        .find(|k| k.0 == key)
        .map_or(Control::Other, |k| k.1)
}

/// One `dk_input_event` (`kind` 1 a key, 2 an encoder turn; the fields as the SDK's header has them) at the block clock reading `now`. A key's press has the stock DOWN flag and its release the TAP flag; an
/// encoder turn is the level encoder's (the one list encoder), pushed when `coarse`.
///
/// # Safety
/// `b` is a live browser.
pub unsafe fn input(
    b: *mut Browser,
    now: u32,
    kind: u32,
    control: u32,
    pressed: u32,
    delta: i32,
    coarse: u32,
) -> u32 {
    let event = match kind {
        1 => ControlEvent::key(
            control_of_key(control),
            EventFlags::from_bits(if pressed != 0 {
                EventFlags::DOWN
            } else {
                EventFlags::TAP
            }),
        ),
        2 => ControlEvent::turn(Control::Level, delta, coarse != 0, coarse != 0),
        _ => return input_result::UNHANDLED,
    };
    // compares, not a `match`: a match over the variants compiles to a jump table in the code section, which the ColdFire image check refuses
    let action = (*b).input(now, &event);
    if action == ListAction::Unhandled {
        input_result::UNHANDLED
    } else if action == ListAction::Moved {
        input_result::MOVED
    } else if action == ListAction::Back {
        input_result::BACK
    } else if matches!(action, ListAction::Picked(_)) {
        input_result::PICKED
    } else {
        // consumed, or LEFT and RIGHT that would adjust an item: a module has no value, the keys are the list's and do nothing
        input_result::CONSUMED
    }
}

/// Defines the `dkm_*` symbols that `dkm_browser.h` declares, over the allocator `alloc` / `free` (`unsafe fn(u32) -> *mut u8`, `unsafe fn(*mut u8)`). The one crate that links the browser into C invokes it once.
#[macro_export]
macro_rules! export_c_api {
    (alloc: $alloc:path, free: $free:path) => {
        #[no_mangle]
        pub unsafe extern "C" fn dkm_mem_alloc(n: u32) -> *mut u8 {
            $alloc(n)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_mem_free(p: *mut u8) {
            $free(p)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_open() -> *mut $crate::Browser {
            $crate::capi::open($alloc)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_close(b: *mut $crate::Browser) {
            $crate::capi::close(b, $free)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_rebuild(
            b: *mut $crate::Browser,
            entries: *const $crate::capi::CEntry,
            n: u32,
        ) {
            $crate::capi::rebuild(b, entries, n)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_count(b: *const $crate::Browser) -> u32 {
            (*b).count() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_cursor(b: *const $crate::Browser) -> u32 {
            (*b).cursor() as u32
        }
        /// One input event; the answer is `DKM_INPUT_*` of the header.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_input(
            b: *mut $crate::Browser,
            now: u32,
            kind: u32,
            control: u32,
            pressed: u32,
            delta: i32,
            coarse: u32,
        ) -> u32 {
            $crate::capi::input(b, now, kind, control, pressed, delta, coarse)
        }
        /// The index of the entry on visible row `row`, or -1 past the last row.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_entry(b: *const $crate::Browser, row: u32) -> i32 {
            (*b).entry_index(row as usize).map_or(-1, |i| i as i32)
        }
    };
}
