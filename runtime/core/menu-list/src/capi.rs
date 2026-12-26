//! The C boundary of the browser (`runtime/apps/digikit-menu/src/dkm_browser.h` declares it): plain functions over a [`Browser`] that C holds as an opaque pointer, and [`export_c_api!`],
//! which defines the `dkm_*` symbols over the allocator of the one place that links it (the system package: the module arena; the host test: the C heap).

use crate::{
    Browser, BrowserAction, Busy, Category, Fit, InfoFacts, Mismatch, ModuleEntry, Pending,
};
use core::mem::size_of;
use dkcontrols::{Chord, ChordSink};

pub mod apply;
pub mod pages;
#[cfg(test)]
mod tests;

/// What the bar says in safe mode.
pub const SAFE_NOTICE: &str = "SAFE MODE: NOT LOADED";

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
    /// `Mismatch`: 0 none, 1 saved but not loaded, 2 loaded but not saved.
    pub mismatch: u8,
    /// `Busy`: 0 none, 1 waiting, 2 loading, 3 unloading.
    pub busy: u8,
    /// 1 for a loaded module with a settings page.
    pub settings: u8,
    /// 1 when this runtime or device does not load the file.
    pub incompatible: u8,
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
        e.mismatch = match self.mismatch {
            1 => Mismatch::NotLoaded,
            2 => Mismatch::UnloadsAtRestart,
            _ => Mismatch::None,
        };
        e.busy = match self.busy {
            1 => Some(Busy::Waiting),
            2 => Some(Busy::Loading),
            3 => Some(Busy::Unloading),
            _ => None,
        };
        e.settings = self.settings != 0;
        e.unmet = self.unmet != 0;
        e.too_big = self.too_big != 0;
        e.incompatible = self.incompatible != 0;
        e
    }
}

/// The status word of `entry` (NUL ended, static), or null when it has none.
///
/// # Safety
/// `entry` is valid, its texts as for [`rebuild`].
pub unsafe fn entry_status(entry: *const CEntry) -> *const u8 {
    (*entry)
        .entry()
        .status()
        .map_or(core::ptr::null(), |s| s.c_word())
}

/// What the menu knows of one module for its INFO page (`dkm_info` of the header). Every text is NUL ended, or null for a fact the menu does not have.
#[repr(C)]
pub struct CInfo {
    pub author: *const u8,
    pub size: *const u8,
    pub dsp: *const u8,
    pub cpu: *const u8,
    pub needs: *const u8,
    /// The first short pool, for `fit` 1.
    pub reason: *const u8,
    /// The header's version word (`major << 16 | minor << 8 | patch`); read when `has_version` is set.
    pub version: u32,
    pub has_version: u8,
    /// 0 fits, 1 does not fit (`reason`), 2 not compatible.
    pub fit: u8,
    /// 1 when a `fit` of 0 is not to be trusted (`dkm_selection_fit_unknown`).
    pub fit_unknown: u8,
    pub traced: u8,
    /// What the boot said of the module, empty or null for none.
    pub result: *const u8,
}

/// The NUL ended text at `p` (at most 64 bytes read), or empty for null or text that is not UTF-8.
unsafe fn cstr<'a>(p: *const u8) -> &'a str {
    if p.is_null() {
        return "";
    }
    let mut n = 0;
    while n < 64 && *p.add(n) != 0 {
        n += 1;
    }
    text(p, n as u32)
}

impl CInfo {
    unsafe fn facts(&self) -> InfoFacts<'_> {
        InfoFacts {
            author: cstr(self.author),
            version: (self.has_version != 0).then_some(self.version),
            size: cstr(self.size),
            dsp: cstr(self.dsp),
            cpu: cstr(self.cpu),
            needs: cstr(self.needs),
            result: cstr(self.result),
            traced: self.traced != 0,
            fit: Fit::of(self.fit, cstr(self.reason), self.fit_unknown != 0),
        }
    }
}

/// `dk_ui_view_set_chords` of core/ui (<dk/platform/ui.h>): the view pool keeps the pointer, so `chords` is a static `CHORDS` list of dkcontrols, whose layout is `dk_chord`. The status is 0 or the
/// pool's refusal; a refusal is the function's to log.
pub type SetChords = unsafe fn(view: *mut u8, chords: *const u8, count: u32, modal: u32) -> i32;

/// Where the chords of the browser's focus go: the view pool, for the view the browser is [connected](Browser::connect) to. Built for one call; owns nothing.
pub struct ViewChords {
    view: *mut u8,
    push: SetChords,
}

impl ViewChords {
    /// The sink of the chords of `view` through `push`, for a model that does not keep its view (the SHORTCUTS page).
    pub fn new(view: *mut u8, push: SetChords) -> ViewChords {
        ViewChords { view, push }
    }
}

/// The sink of `b`'s chords through `push`.
///
/// # Safety
/// `b` is a live browser.
pub unsafe fn view_chords(b: *const Browser, push: SetChords) -> ViewChords {
    ViewChords {
        view: (*b).view(),
        push,
    }
}

impl ChordSink for ViewChords {
    fn set_chords(&mut self, chords: &'static [Chord], modal: bool) {
        // not connected: there is no view to push to, and `connect` pushes the current list
        if self.view.is_null() {
            return;
        }
        // an empty list is the null pointer with a count of 0, as the header of core/ui says
        let at = if chords.is_empty() {
            core::ptr::null()
        } else {
            chords.as_ptr().cast::<u8>()
        };
        // SAFETY: the view is the one the browser was connected to; the list is static
        unsafe { (self.push)(self.view, at, chords.len() as u32, u32::from(modal)) };
    }
}

/// The chords sink of a view that is no browser.
pub fn view_chords_of(view: *mut u8, push: SetChords) -> ViewChords {
    ViewChords { view, push }
}

/// Connects the browser to `view`: its chords go there from now on, and the focused component's are pushed now.
///
/// # Safety
/// `b` is a live browser; `view` is an open view of core/ui that stays open until the browser is closed.
pub unsafe fn connect(b: *mut Browser, view: *mut u8, push: SetChords) {
    let mut sink = ViewChords { view, push };
    (*b).connect(view, &mut sink);
}

/// Opens the INFO page of `entry` from `info`.
///
/// # Safety
/// `b` is a live browser; `entry` and `info` are valid and their texts stay valid for the call.
pub unsafe fn open_info(
    b: *mut Browser,
    entry: *const CEntry,
    info: *const CInfo,
    sink: &mut dyn ChordSink,
) {
    (*b).open_info(&(*entry).entry(), &(*info).facts(), sink);
}

/// INFO row `i`: its label and its value, each into its buffer (see `dkm_browser_info_row`); returns 0 when there is no such row.
///
/// # Safety
/// `b` is a live browser; each buffer is valid for its `cap` writes.
pub unsafe fn info_row(
    b: *const Browser,
    i: u32,
    label: *mut u8,
    label_cap: u32,
    value: *mut u8,
    value_cap: u32,
) -> u32 {
    if label.is_null() || value.is_null() || label_cap == 0 || value_cap == 0 {
        return 0;
    }
    let l = core::slice::from_raw_parts_mut(label, label_cap as usize - 1);
    let v = core::slice::from_raw_parts_mut(value, value_cap as usize - 1);
    match (*b).info_row(i as usize, l, v) {
        Some((nl, nv)) => {
            *label.add(nl) = 0;
            *value.add(nv) = 0;
            1
        }
        None => 0,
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

/// The rows the list's box and the open panel's box hold, from the frame just drawn (see `dkm_browser_set_shown`).
///
/// # Safety
/// `b` is a live browser.
pub unsafe fn set_shown(b: *mut Browser, list_rows: u32, panel_rows: u32) {
    (*b).set_shown(list_rows as usize, panel_rows as usize);
}

/// What the list did with an input event, as `dkm_browser_input` answers (`DKM_INPUT_*` of the header: the one place that names the values; a test compares).
pub mod input_result {
    pub const UNHANDLED: u32 = 0;
    pub const CONSUMED: u32 = 1;
    pub const MOVED: u32 = 2;
    pub const PICKED: u32 = 3;
    pub const BACK: u32 = 4;
    pub const CHANGED: u32 = 5;
    pub const INFO: u32 = 6;
    pub const SETTINGS: u32 = 7;
}

/// One `dk_input_event` as C gives it (`kind` 1 a key, 2 an encoder turn; the fields as the SDK's header has them). A key carries the firmware's own flag bits (DOWN for a press, TAP for a release that ends a
/// tap); an encoder turn is the level encoder's (the one list encoder), pushed when `coarse`.
#[derive(Clone, Copy)]
pub struct RawEvent {
    pub kind: u32,
    pub control: u32,
    pub flags: u32,
    pub delta: i32,
    pub coarse: u32,
}

/// One input event at the block clock reading `now`.
///
/// # Safety
/// `b` is a live browser.
pub unsafe fn input(b: *mut Browser, now: u32, raw: RawEvent, sink: &mut dyn ChordSink) -> u32 {
    let Some(event) =
        dkcontrols::control_event(raw.kind, raw.control, raw.flags, raw.delta, raw.coarse != 0)
    else {
        return input_result::UNHANDLED;
    };
    // compares, not a `match`: a match over the variants compiles to a jump table in the code section, which the ColdFire image check refuses
    let action = (*b).input(now, &event, sink);
    if action == BrowserAction::Unhandled {
        input_result::UNHANDLED
    } else if action == BrowserAction::Moved {
        input_result::MOVED
    } else if action == BrowserAction::Back {
        input_result::BACK
    } else if action == BrowserAction::Changed {
        input_result::CHANGED
    } else if matches!(action, BrowserAction::InfoWanted(_)) {
        input_result::INFO
    } else if matches!(action, BrowserAction::SettingsWanted(_)) {
        input_result::SETTINGS
    } else if matches!(action, BrowserAction::Picked(_)) {
        input_result::PICKED
    } else {
        input_result::CONSUMED
    }
}

/// The text a query writes into the caller's buffer of `cap` bytes, as C wants it: cut to leave room, then a NUL; returns its length.
///
/// # Safety
/// `out` is valid for `cap` writes (or `cap` is 0).
unsafe fn write_text(out: *mut u8, cap: u32, write: impl FnOnce(&mut [u8]) -> usize) -> u32 {
    if out.is_null() || cap == 0 {
        return 0;
    }
    let buf = core::slice::from_raw_parts_mut(out, cap as usize);
    let n = write(&mut buf[..cap as usize - 1]);
    buf[n] = 0;
    n as u32
}

/// The open panel's side (see `dkm_browser_panel_side`).
///
/// # Safety
/// `b` is a live browser.
pub unsafe fn panel_side(b: *const Browser) -> u32 {
    let side = (*b).panel_side();
    if side == Some(dkcontrols::PanelSide::Left) {
        1
    } else if side.is_some() {
        2
    } else {
        0
    }
}

/// The text of left panel row `i` (see `dkm_browser_panel_item`).
///
/// # Safety
/// `b` is a live browser; `out` as for [`write_text`].
pub unsafe fn panel_item(b: *const Browser, i: u32, out: *mut u8, cap: u32) -> u32 {
    write_text(out, cap, |buf| (*b).panel_item(i as usize, buf))
}

/// The filter bar's text (see `dkm_browser_bar`).
///
/// # Safety
/// `b` is a live browser; `out` as for [`write_text`].
pub unsafe fn bar(b: *const Browser, out: *mut u8, cap: u32) -> u32 {
    write_text(out, cap, |buf| (*b).bar_text(buf))
}

/// Defines the `dkm_*` symbols that `dkm_browser.h` declares, over the allocator `alloc` / `free` (`unsafe fn(u32) -> *mut u8`, `unsafe fn(*mut u8)`). The one crate that links the browser into C invokes it once.
#[macro_export]
macro_rules! export_c_api {
    (alloc: $alloc:path, free: $free:path, set_chords: $set_chords:path, selection: $selection:path, run: $run:path, menu_rows: $menu_rows:path) => {
        /// The one pending selection and the one apply run of the menu.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_get() -> *mut $crate::Selection {
            $selection()
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_apply_get() -> *mut $crate::ApplyRun {
            $run()
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_read(
            s: *mut $crate::Selection,
            list: *const $crate::capi::apply::CSavedList,
        ) -> i32 {
            $crate::capi::apply::read(s, list)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_load(
            s: *mut $crate::Selection,
            scan: *const $crate::capi::apply::CScan,
        ) {
            $crate::capi::apply::load(s, scan)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_save(
            s: *const $crate::Selection,
            scan: *const $crate::capi::apply::CScan,
            list: *const $crate::capi::apply::CSavedList,
        ) -> i32 {
            $crate::capi::apply::save(s, scan, list)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_unread(s: *mut $crate::Selection) {
            (*s).unread()
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_savable(s: *const $crate::Selection) -> u32 {
            u32::from((*s).savable())
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_toggle(
            s: *mut $crate::Selection,
            i: u32,
            fits: unsafe extern "C" fn(*mut u8, *const u8) -> i32,
            ctx: *mut u8,
        ) -> u32 {
            $crate::capi::apply::toggle(s, i, fits, ctx)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_entry(
            s: *const $crate::Selection,
            run: *const $crate::ApplyRun,
            i: u32,
            path: *const u8,
            len: u32,
            out: *mut $crate::capi::CEntry,
        ) -> u32 {
            $crate::capi::apply::entry(s, run, i, path, len, out)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_leave(
            s: *const $crate::Selection,
            safe: u32,
            n: *mut u32,
        ) -> u32 {
            $crate::capi::apply::leave(s, safe, n)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_is_ticked(
            s: *const $crate::Selection,
            i: u32,
        ) -> u32 {
            (*s).is_ticked(i as usize) as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_fit_unknown(
            s: *const $crate::Selection,
            i: u32,
        ) -> u32 {
            (*s).fit_unknown(i as usize) as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_ticked(s: *const $crate::Selection) -> *const u8 {
            (*s).ticked_bytes()
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_discard(s: *mut $crate::Selection) {
            (*s).discard()
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_selection_saved(s: *mut $crate::Selection) {
            (*s).saved()
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_apply_running(run: *const $crate::ApplyRun) -> u32 {
            (*run).running() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_apply_plan(
            run: *mut $crate::ApplyRun,
            s: *const $crate::Selection,
            safe: u32,
            path: unsafe extern "C" fn(*mut u8, u32) -> *const u8,
            ctx: *mut u8,
        ) -> u32 {
            $crate::capi::apply::plan(run, s, safe, path, ctx)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_apply_poll(
            run: *mut $crate::ApplyRun,
            jobs: *const $crate::capi::apply::CJobs,
            code: *mut i32,
        ) -> u32 {
            $crate::capi::apply::poll(run, jobs, code)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_apply_stop(run: *mut $crate::ApplyRun) {
            (*run).stop()
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_apply_path(run: *const $crate::ApplyRun) -> *const u8 {
            $crate::capi::apply::path(run)
        }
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
        pub unsafe extern "C" fn dkm_browser_set_locked(b: *mut $crate::Browser, locked: u32) {
            let mut sink = $crate::capi::view_chords(b, $set_chords);
            (*b).set_locked(locked != 0, &mut sink)
        }
        /// 1: the bar says `SAFE MODE: NOT LOADED`.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_set_safe(b: *mut $crate::Browser, safe: u32) {
            (*b).set_notice(if safe != 0 {
                $crate::capi::SAFE_NOTICE
            } else {
                ""
            })
        }
        /// 1: the bar says `MAY NOT SHOW ALL`.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_set_partial(b: *mut $crate::Browser, partial: u32) {
            (*b).set_partial(partial != 0)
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
            flags: u32,
            delta: i32,
            coarse: u32,
        ) -> u32 {
            let mut sink = $crate::capi::view_chords(b, $set_chords);
            let raw = $crate::capi::RawEvent {
                kind,
                control,
                flags,
                delta,
                coarse,
            };
            $crate::capi::input(b, now, raw, &mut sink)
        }
        /// Connects the browser to its open view: its chords go there.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_connect(b: *mut $crate::Browser, view: *mut u8) {
            $crate::capi::connect(b, view, $set_chords)
        }
        /// The rows the list's box and the open panel's box hold, from the frame just drawn.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_set_shown(
            b: *mut $crate::Browser,
            list_rows: u32,
            panel_rows: u32,
        ) {
            $crate::capi::set_shown(b, list_rows, panel_rows)
        }
        /// 0 no panel open, 1 the left panel, 2 the right panel.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_side(b: *const $crate::Browser) -> u32 {
            $crate::capi::panel_side(b)
        }
        /// The status word of an entry (NUL ended, static text), or null.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_entry_status(entry: *const $crate::capi::CEntry) -> *const u8 {
            $crate::capi::entry_status(entry)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_info_open(
            b: *mut $crate::Browser,
            entry: *const $crate::capi::CEntry,
            info: *const $crate::capi::CInfo,
        ) {
            let mut sink = $crate::capi::view_chords(b, $set_chords);
            $crate::capi::open_info(b, entry, info, &mut sink)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_info_is_open(b: *const $crate::Browser) -> u32 {
            (*b).info_open() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_info_count(b: *const $crate::Browser) -> u32 {
            (*b).info_count() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_info_top(b: *const $crate::Browser) -> u32 {
            (*b).info_top() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_info_set_lines(
            b: *mut $crate::Browser,
            lines: u32,
            fit: u32,
        ) {
            (*b).set_info_lines(lines as usize, fit as usize)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_info_row(
            b: *const $crate::Browser,
            i: u32,
            label: *mut u8,
            label_cap: u32,
            value: *mut u8,
            value_cap: u32,
        ) -> u32 {
            $crate::capi::info_row(b, i, label, label_cap, value, value_cap)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_open(b: *const $crate::Browser) -> u32 {
            (*b).panel_open() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_checks(b: *const $crate::Browser) -> u32 {
            (*b).panel_checks() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_count(b: *const $crate::Browser) -> u32 {
            (*b).panel_count() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_selected(b: *const $crate::Browser) -> u32 {
            (*b).panel_selected() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_top(b: *const $crate::Browser) -> u32 {
            (*b).panel_top() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_item(
            b: *const $crate::Browser,
            i: u32,
            out: *mut u8,
            cap: u32,
        ) -> u32 {
            $crate::capi::panel_item(b, i, out, cap)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_panel_checked(
            b: *const $crate::Browser,
            i: u32,
        ) -> u32 {
            (*b).panel_checked(i as usize) as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_bar(
            b: *const $crate::Browser,
            out: *mut u8,
            cap: u32,
        ) -> u32 {
            $crate::capi::bar(b, out, cap)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_empty_result(b: *const $crate::Browser) -> u32 {
            (*b).is_empty_result() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_about_row(
            facts: *const $crate::capi::pages::CAbout,
            i: u32,
            out: *mut $crate::Row,
        ) -> u32 {
            $crate::capi::pages::about_row(facts, i, out)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_health_row(
            h: *const dkrt_sdk::DkrtHealth,
            i: u32,
            out: *mut $crate::Row,
        ) -> u32 {
            $crate::capi::pages::health_row(h, i, out)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_memory_row(
            pools: *const dkrt_sdk::DkrtPool,
            count: u32,
            arena_free: u32,
            i: u32,
            out: *mut $crate::Row,
        ) -> u32 {
            $crate::capi::pages::memory_row(pools, count, arena_free, i, out)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_root_open(safe: *const u8) -> *mut $crate::RootList {
            $crate::capi::pages::root_open($alloc, $menu_rows(), safe)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_root_sync(
            root: *mut $crate::RootList,
            page: *mut $crate::Page,
        ) {
            $crate::capi::pages::root_sync(root, $menu_rows(), page)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_root_count(root: *const $crate::RootList) -> u32 {
            $crate::capi::pages::root_count(root)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_root_line(root: *const $crate::RootList) -> u32 {
            $crate::capi::pages::root_line(root)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_root_row(
            root: *const $crate::RootList,
            i: u32,
            out: *mut $crate::RowText<{ $crate::ROOT_TEXT_BYTES }>,
        ) {
            $crate::capi::pages::root_row(root, $menu_rows(), i, out)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_root_action(root: *const $crate::RootList, row: u32) -> u32 {
            $crate::capi::pages::root_action(root, row)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_root_pick(root: *mut $crate::RootList, row: u32) -> i32 {
            $crate::capi::pages::root_pick(root, $menu_rows(), row)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_page_open(kind: u32) -> *mut $crate::Page {
            $crate::capi::pages::page_open($alloc, kind)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_page_close(p: *mut $crate::Page) {
            if !p.is_null() {
                $free(p.cast())
            }
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_page_connect(p: *mut $crate::Page, view: *mut u8) {
            let mut sink = $crate::capi::view_chords_of(view, $set_chords);
            $crate::capi::pages::page_connect(p, view, &mut sink)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_page_set_rows(p: *mut $crate::Page, rows: u32, fit: u32) {
            (*p).set_rows(rows as usize, fit as usize)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_page_cursor(p: *const $crate::Page) -> u32 {
            (*p).cursor() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_page_top(p: *const $crate::Page) -> u32 {
            (*p).top() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dkm_page_input(
            p: *mut $crate::Page,
            now: u32,
            kind: u32,
            control: u32,
            flags: u32,
            delta: i32,
            coarse: u32,
            row: *mut u32,
        ) -> u32 {
            let event = $crate::capi::RawEvent {
                kind,
                control,
                flags,
                delta,
                coarse,
            };
            $crate::capi::pages::page_input(p, now, event, row)
        }
        /// The index of the entry on visible row `row`, or -1 past the last row.
        #[no_mangle]
        pub unsafe extern "C" fn dkm_browser_entry(b: *const $crate::Browser, row: u32) -> i32 {
            (*b).entry_index(row as usize).map_or(-1, |i| i as i32)
        }
    };
}
