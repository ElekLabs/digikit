//! The model behind the menu's scenario stories (`sdk/stories/scenarios/menu.c`): the `dkm_*` symbols of the DIGIKIT menu over the real `Selection`, `ApplyRun` and `Browser`, as the system
//! package exports them, so that a story's picture is what the device's own `browser_view.c` draws. The card and the runtime's jobs are the story's.
use dkrt_menu_list::fake::FakeMenuRows;
use dkrt_menu_list::{ApplyRun, Selection, Status};
use std::cell::UnsafeCell;

/// The one selection and the one run, as the menu has them. The runner draws on one thread.
struct One<T>(UnsafeCell<T>);
// SAFETY: the stories are drawn one after another on one thread; only the C of the story in hand reaches the value
unsafe impl<T> Sync for One<T> {}

static SELECTION: One<Selection> = One(UnsafeCell::new(Selection::new()));
static RUN: One<ApplyRun> = One(UnsafeCell::new(ApplyRun::new()));

unsafe fn selection() -> *mut Selection {
    SELECTION.0.get()
}

unsafe fn apply_run() -> *mut ApplyRun {
    RUN.0.get()
}

extern "C" {
    fn calloc(count: usize, size: usize) -> *mut u8;
    fn free(block: *mut u8);
}

unsafe fn alloc(n: u32) -> *mut u8 {
    calloc(1, n as usize)
}

unsafe fn release(block: *mut u8) {
    free(block)
}

/// A story's view takes no keys from a pool, so its chords go nowhere.
unsafe fn set_chords(_view: *mut u8, _chords: *const u8, _count: u32, _modal: u32) -> i32 {
    0
}

/// The registry of the root's module rows: the story's names.
static MENU_ROWS: One<FakeMenuRows> = One(UnsafeCell::new(FakeMenuRows::new()));

unsafe fn rows() -> *mut FakeMenuRows {
    MENU_ROWS.0.get()
}

fn menu_rows() -> &'static FakeMenuRows {
    // SAFETY: as for `One`; the story sets its rows before the model reads them
    unsafe { &*rows() }
}

/// The module rows of the story in hand, in load order.
///
/// # Safety
/// `names` holds `count` NUL ended texts.
#[no_mangle]
pub unsafe extern "C" fn menu_story_rows(names: *const *const core::ffi::c_char, count: u32) {
    // SAFETY: as for `One`; no reference of the model's is held between its calls
    let rows = &mut *rows();
    *rows = FakeMenuRows::new();
    for i in 0..count as usize {
        rows.add(&core::ffi::CStr::from_ptr(*names.add(i)).to_string_lossy());
    }
}

/// No removal of a module is kept without the runtime.
unsafe fn unticked(_path: &[u8]) {}

dkrt_menu_list::export_c_api!(
    alloc: alloc,
    free: release,
    set_chords: set_chords,
    selection: selection,
    run: apply_run,
    menu_rows: menu_rows,
    unticked: unticked
);

/// The story that shows each status word. A new status does not compile until it has one here; `dk-stories` fails when the named story is missing.
pub fn story_of(status: Status) -> &'static str {
    match status {
        Status::Waiting => "menu-status-waiting",
        Status::Loading => "menu-status-loading",
        Status::Unloading => "menu-status-unloading",
        Status::RestartNeeded => "menu-status-restart-needed",
        Status::NotLoaded => "menu-status-not-loaded",
        Status::UnloadsAtRestart => "menu-status-unloads-at-restart",
        Status::NotCompatible => "menu-status-not-compatible",
        Status::TooBig => "menu-status-too-big",
        Status::WillLoad => "menu-status-will-load",
        Status::WillUnload => "menu-status-will-unload",
        Status::Loaded => "menu-status-loaded",
    }
}
