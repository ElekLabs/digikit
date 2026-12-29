//! The C boundary of the menu's pages (`runtime/apps/digikit-menu/src/dkm_pages.h` declares it): the rows of ABOUT, HEALTH and MEMORY, the root's [`RootList`], and the [`Page`] behind their views.

use super::RawEvent;
use crate::about::{self, AboutFacts};
use crate::page::{Page, PageAnswer, PageKind};
use crate::root::{self, RootList};
use crate::{health, memory, MenuRows, Row, RowText};
use dkcontrols::ChordSink;
use dkrt_sdk::{DkrtDiag, DkrtHealth, DkrtPool};

#[cfg(test)]
mod tests;

/// `DKM_PAGE_*` of the header: what an event did.
pub mod page_result {
    pub const UNHANDLED: u32 = 0;
    pub const CONSUMED: u32 = 1;
    pub const PICKED: u32 = 2;
    pub const BACK: u32 = 3;
}

/// What the menu knows for ABOUT (`dkm_about` of the header).
#[repr(C)]
pub struct CAbout {
    pub version: *const u8,
    /// Why safe mode is on, null when it is not.
    pub safe: *const u8,
    pub diag: *const DkrtDiag,
    /// The boot's `k`th module with no file, its name and result into the buffers; 0 past the last.
    pub unlisted:
        unsafe extern "C" fn(ctx: *const u8, k: u32, name: *mut u8, result: *mut u8) -> u32,
    pub ctx: *const u8,
    /// The boot modules with no file: `unlisted` takes 0 up to this.
    pub unlisted_count: u32,
    pub runtime: u32,
    pub boot_loaded: u32,
    pub boot_count: u32,
    pub modules_loaded: u32,
    pub free: u32,
    pub selection_error: u32,
}

/// The NUL ended text at `p`, empty for null or for text that is not UTF-8.
unsafe fn text<'a>(p: *const u8) -> &'a str {
    if p.is_null() {
        return "";
    }
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    core::str::from_utf8(core::slice::from_raw_parts(p, n)).unwrap_or("")
}

/// `dkm_about_row`.
///
/// # Safety
/// `facts` and `out` are live; its texts are NUL ended and `unlisted` writes into buffers of the header's sizes.
pub unsafe fn about_row(facts: *const CAbout, i: u32, out: *mut Row) -> u32 {
    let f = &*facts;
    let unlisted = |k: usize,
                    name: &mut RowText<{ about::NAME_BYTES }>,
                    result: &mut RowText<{ about::RESULT_BYTES }>| {
        // SAFETY: the menu's function takes the ctx it came with; a `RowText` is its bytes
        unsafe {
            (f.unlisted)(
                f.ctx,
                k as u32,
                core::ptr::from_mut(name).cast(),
                core::ptr::from_mut(result).cast(),
            ) != 0
        }
    };
    about::row(
        &AboutFacts {
            version: text(f.version),
            runtime: f.runtime,
            boot_loaded: f.boot_loaded,
            boot_count: f.boot_count,
            modules_loaded: f.modules_loaded,
            free: f.free,
            safe: text(f.safe),
            selection_error: f.selection_error != 0,
            diag: &*f.diag,
            unlisted_count: f.unlisted_count as usize,
            unlisted: &unlisted,
        },
        i as usize,
        &mut *out,
    ) as u32
}

/// `dkm_health_row`.
///
/// # Safety
/// `h` and `out` are live.
pub unsafe fn health_row(h: *const DkrtHealth, i: u32, out: *mut Row) -> u32 {
    health::row(&*h, i as usize, &mut *out) as u32
}

/// `dkm_memory_row`.
///
/// # Safety
/// `pools` holds `count` pools and `out` is live.
pub unsafe fn memory_row(
    pools: *const DkrtPool,
    count: u32,
    arena_free: u32,
    i: u32,
    out: *mut Row,
) -> u32 {
    memory::row(
        core::slice::from_raw_parts(pools, count as usize),
        arena_free,
        i as usize,
        &mut *out,
    ) as u32
}

/// `dkm_root_open`: the root's rows in a block of `alloc`, or null. The menu frees the block.
///
/// # Safety
/// `alloc` gives blocks aligned for a `RootList`, or null; `safe` is null or NUL ended.
pub unsafe fn root_open(
    alloc: unsafe fn(u32) -> *mut u8,
    rows: &impl MenuRows,
    safe: *const u8,
) -> *mut RootList {
    let slot = alloc(core::mem::size_of::<RootList>() as u32).cast::<RootList>();
    if !slot.is_null() {
        slot.write(RootList::new(text(safe), rows));
    }
    slot
}

/// `dkm_root_sync`.
///
/// # Safety
/// `root` and `page` are live.
pub unsafe fn root_sync(root: *mut RootList, rows: &impl MenuRows, page: *mut Page) {
    if let Some(cursor) = (*root).sync(rows, (*page).cursor()) {
        (*page).select((*root).count(), cursor);
    }
}

/// `dkm_root_count`.
///
/// # Safety
/// `root` is live.
pub unsafe fn root_count(root: *const RootList) -> u32 {
    (*root).count() as u32
}

/// `dkm_root_line`.
///
/// # Safety
/// `root` is live.
pub unsafe fn root_line(root: *const RootList) -> u32 {
    (*root).first_module().unwrap_or(0) as u32
}

/// `dkm_root_row`.
///
/// # Safety
/// `root` is live and `out` holds `DKM_ROOT_TEXT` bytes.
pub unsafe fn root_row(
    root: *const RootList,
    rows: &impl MenuRows,
    i: u32,
    out: *mut RowText<{ root::TEXT_BYTES }>,
) {
    (*root).text(rows, i as usize, &mut *out)
}

/// `dkm_root_action`.
///
/// # Safety
/// `root` is live.
pub unsafe fn root_action(root: *const RootList, row: u32) -> u32 {
    (*root).action(row as usize) as u32
}

/// `dkm_root_pick`: YES on a module row; 0 when there is nothing to say.
///
/// # Safety
/// `root` is live.
pub unsafe fn root_pick(root: *mut RootList, rows: &impl MenuRows, row: u32) -> i32 {
    (*root).open(rows, row as usize).unwrap_or(0)
}

/// `dkm_page_open`: a page in a block of `alloc`, or null. `kind` 0 is a menu, else a scroll page.
///
/// # Safety
/// `alloc` gives blocks aligned for a `Page`, or null.
pub unsafe fn page_open(alloc: unsafe fn(u32) -> *mut u8, kind: u32) -> *mut Page {
    let slot = alloc(core::mem::size_of::<Page>() as u32).cast::<Page>();
    if !slot.is_null() {
        let kind = if kind == PageKind::Menu as u32 {
            PageKind::Menu
        } else {
            PageKind::Scroll
        };
        slot.write(Page::new(kind));
    }
    slot
}

/// `dkm_page_input`: a `dk_input_event` to the page; the row of a pick into `row`.
///
/// # Safety
/// `page` is live and `row` valid for a write.
pub unsafe fn page_input(page: *mut Page, now: u32, event: RawEvent, row: *mut u32) -> u32 {
    let Some(event) = dkcontrols::control_event(
        event.kind,
        event.control,
        event.flags,
        event.delta,
        event.coarse != 0,
    ) else {
        return page_result::UNHANDLED;
    };
    let answer = (*page).input(now, &event);
    // compares, not a `match`: see [`super`]
    if answer == PageAnswer::Unhandled {
        page_result::UNHANDLED
    } else if answer == PageAnswer::Back {
        page_result::BACK
    } else if let PageAnswer::Picked(n) = answer {
        *row = n as u32;
        page_result::PICKED
    } else {
        page_result::CONSUMED
    }
}

/// `dkm_page_connect`.
///
/// # Safety
/// `page` is live.
pub unsafe fn page_connect(page: *mut Page, view: *mut u8, sink: &mut dyn ChordSink) {
    (*page).connect(view, sink);
}
