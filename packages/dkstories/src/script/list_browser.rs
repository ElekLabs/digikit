//! The device's own browser behind a LIST script: `dkrt-menu-list`'s `Browser`, opened, filled and fed through the same C entry points the MODULES view calls (`capi::rebuild` and `capi::input`),
//! so its rows on screen, its sensitivity, its stock list feel and its sort are the device's, not a copy.
use super::c_types::{CListEntry, CScript};
use dkcontrols::{Chord, ChordSink};
use dkrt_menu_list::capi::{self, input_result, CEntry};
use dkrt_menu_list::Browser;
use std::ffi::CStr;
use std::mem::MaybeUninit;

/// The view pool's copy of the chords is not a story's business.
struct NoSink;
impl ChordSink for NoSink {
    fn set_chords(&mut self, _chords: &'static [Chord], _modal: bool) {}
}

pub struct ListBrowser {
    browser: *mut Browser,
    count: u32,
}

impl ListBrowser {
    /// A browser over the script's entries. The entries' text stays alive in the story file.
    pub fn new(script: &CScript) -> ListBrowser {
        let declared: &[CListEntry] = if script.entries.is_null() {
            &[]
        } else {
            // SAFETY: a script's entry table: `entry_count` entries of static text in the story file
            unsafe { std::slice::from_raw_parts(script.entries, script.entry_count as usize) }
        };
        let entries: Vec<CEntry> = declared
            .iter()
            .map(|e| {
                // SAFETY: `id` and `name` are NUL-terminated static strings of the story file
                let (id, name) = unsafe { (CStr::from_ptr(e.id), CStr::from_ptr(e.name)) };
                CEntry {
                    id: id.as_ptr().cast(),
                    id_len: id.to_bytes().len() as u32,
                    name: name.as_ptr().cast(),
                    name_len: name.to_bytes().len() as u32,
                    category: 0,
                    loaded: 0,
                    pending: 0,
                    unmet: 0,
                    too_big: 0,
                    mismatch: 0,
                    busy: 0,
                    settings: 0,
                    incompatible: 0,
                    restart: 0,
                }
            })
            .collect();
        let slot = Box::into_raw(Box::new(MaybeUninit::<Browser>::uninit())).cast::<Browser>();
        // SAFETY: `slot` is a fresh allocation for a `Browser`; the entries' text is static
        unsafe {
            Browser::init(slot);
            capi::rebuild(slot, entries.as_ptr(), entries.len() as u32);
            ListBrowser {
                count: (*slot).count() as u32,
                browser: slot,
            }
        }
    }

    /// One `dk_input_event` at the block clock reading `now`; whether the list took it.
    pub fn input(&mut self, now: u32, e: &super::c_types::CEvent) -> bool {
        // SAFETY: `browser` is live until drop
        let result = unsafe {
            capi::input(
                self.browser,
                now,
                capi::RawEvent {
                    kind: e.kind,
                    control: e.control,
                    flags: e.flags,
                    delta: e.delta,
                    coarse: e.coarse,
                },
                &mut NoSink,
            )
        };
        result != input_result::UNHANDLED
    }

    pub fn cursor(&self) -> u32 {
        // SAFETY: `browser` is live until drop
        unsafe { (*self.browser).cursor() as u32 }
    }

    /// The open side panel: 0 the left one, 1 the right one, -1 none.
    pub fn panel(&self) -> i32 {
        // SAFETY: `browser` is live until drop
        match unsafe { (*self.browser).panel_side() } {
            Some(dkcontrols::PanelSide::Left) => 0,
            Some(_) => 1,
            None => -1,
        }
    }

    /// The entry of the script shown on `row` (the browser sorts), or -1 past the last row.
    pub fn entry_of_row(&self, row: u32) -> i32 {
        if row >= self.count {
            return -1;
        }
        // SAFETY: `browser` is live until drop
        unsafe {
            (*self.browser)
                .entry_index(row as usize)
                .map_or(-1, |i| i as i32)
        }
    }
}

impl Drop for ListBrowser {
    fn drop(&mut self) {
        // SAFETY: `browser` came from `Box::into_raw` of a `MaybeUninit<Browser>` initialised by `Browser::init`; a `Browser` needs no drop beyond its memory
        unsafe { drop(Box::from_raw(self.browser.cast::<MaybeUninit<Browser>>())) }
    }
}
