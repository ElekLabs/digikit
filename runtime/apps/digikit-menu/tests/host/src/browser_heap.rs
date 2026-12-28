//! The memory of the MODULES browser view for the C harness (runtime/platform/ui/host/tests/c/browser_fake.c): the host's heap behind the `dkm_*` symbols that the system package defines over the module arena.
//! It counts the blocks that are out, so a test sees a view that leaks.

use dkrt_abi::ui_task::UiTask;
use dkrt_menu_list::fake::FakeMenuRows;
use dkrt_menu_list::{ApplyRun, Selection};
use std::alloc::{alloc, dealloc, Layout};
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

/// What a block carries before the bytes the caller asked for: its size, kept to give the same layout back (16 keeps the block's own bytes aligned as the arena does).
const HEAD: usize = 16;

/// The tests of the harness run one at a time (`session()`), so one count serves them all.
static LIVE: AtomicI64 = AtomicI64::new(0);

unsafe fn heap_alloc(n: u32) -> *mut u8 {
    let size = HEAD + n as usize;
    let p = alloc(Layout::from_size_align(size, 16).expect("layout"));
    if p.is_null() {
        return p;
    }
    (p as *mut usize).write(size);
    LIVE.fetch_add(1, Ordering::Relaxed);
    p.add(HEAD)
}

unsafe fn heap_free(p: *mut u8) {
    if p.is_null() {
        return;
    }
    let base = p.sub(HEAD);
    let size = (base as *const usize).read();
    dealloc(base, Layout::from_size_align(size, 16).expect("layout"));
    LIVE.fetch_sub(1, Ordering::Relaxed);
}

/// The chords the browser pushed last, as the view pool would keep them: how many, and whether modal (the tests read them).
static PUSHED_COUNT: AtomicU32 = AtomicU32::new(0);
static PUSHED_MODAL: AtomicU32 = AtomicU32::new(0);
static PUSHES: AtomicU32 = AtomicU32::new(0);

unsafe fn host_set_chords(_view: *mut u8, _chords: *const u8, count: u32, modal: u32) -> i32 {
    PUSHED_COUNT.store(count, Ordering::Relaxed);
    PUSHED_MODAL.store(modal, Ordering::Relaxed);
    PUSHES.fetch_add(1, Ordering::Relaxed);
    0
}

/// The harness's own selection and apply run (the system package's are its statics): the tests run one at a time.
static SELECTION: UiTask<UnsafeCell<Selection>> = UiTask::new(UnsafeCell::new(Selection::new()));
static APPLY_RUN: UiTask<UnsafeCell<ApplyRun>> = UiTask::new(UnsafeCell::new(ApplyRun::new()));

fn selection() -> *mut Selection {
    SELECTION.get().get()
}

fn apply_run() -> *mut ApplyRun {
    APPLY_RUN.get().get()
}

/// A fresh selection and no run, as after a boot.
#[no_mangle]
pub extern "C" fn bh_reset_menu() {
    // SAFETY: the tests run one at a time and no reference into the statics is held
    unsafe {
        *selection() = Selection::new();
        *apply_run() = ApplyRun::new();
    }
    with_menu_rows(|rows| *rows = FakeMenuRows::new());
}

/// The registry of the root's module rows, with no row after a reset.
static MENU_ROWS: UiTask<UnsafeCell<FakeMenuRows>> =
    UiTask::new(UnsafeCell::new(FakeMenuRows::new()));

fn menu_rows() -> &'static FakeMenuRows {
    // SAFETY: the tests run one at a time, and a change of the rows ends before the menu reads them
    unsafe { &*MENU_ROWS.get().get() }
}

/// Changes the module rows, as a load or an unload does.
pub fn with_menu_rows<R>(change: impl FnOnce(&mut FakeMenuRows) -> R) -> R {
    // SAFETY: as in `menu_rows`; no reference of the menu's is held between its calls
    change(unsafe { &mut *MENU_ROWS.get().get() })
}

/// No removal of a module is kept without the runtime.
unsafe fn edited(_path: &[u8], _ticked: bool) {}

dkrt_menu_list::export_c_api!(
    alloc: heap_alloc,
    free: heap_free,
    set_chords: host_set_chords,
    selection: selection,
    run: apply_run,
    menu_rows: menu_rows,
    edited: edited
);

/// The chords the browser pushed last (how many), whether they were modal, and how many pushes there were.
#[no_mangle]
pub extern "C" fn bh_chord_count() -> u32 {
    PUSHED_COUNT.load(Ordering::Relaxed)
}

#[no_mangle]
pub extern "C" fn bh_chord_modal() -> u32 {
    PUSHED_MODAL.load(Ordering::Relaxed)
}

#[no_mangle]
pub extern "C" fn bh_chord_pushes() -> u32 {
    PUSHES.load(Ordering::Relaxed)
}

/// Blocks handed out and not yet given back, (the tests read the difference).
#[no_mangle]
pub extern "C" fn bh_live() -> i64 {
    LIVE.load(Ordering::Relaxed)
}
