//! [`TextSlot`]: the scroll of a text page in the memory core/ui gives it. core/ui keeps one slot per text page, of the bytes [`TextSlot::bytes`] answers (its first word the slot's own size) and calls
//! the package's `ui.text_page` hook with the slot on every call; the package keeps no state, so the page is freed with the menu and there is nothing to leak or to forget. Every entry reads the size
//! word first and refuses a slot that cannot hold a [`TextSlot`] before it reads or writes anything else.

use crate::text_page::TextPage;
use dkrt_sdk::{E_CONTRACT, OK, UI_TEXT_UNHANDLED};

/// The slot: its size word (written by core/ui) and the page.
#[repr(C)]
pub struct TextSlot {
    size: u32,
    page: TextPage,
}

impl TextSlot {
    /// The bytes a slot needs, in this build's own layout: what core/ui asks (`ui.text_page.slot_bytes`) and gives, so the device and a 64-bit host each size their own.
    pub const BYTES: usize = core::mem::size_of::<TextSlot>();

    /// [`Self::BYTES`] for the hook table.
    ///
    /// # Safety
    /// Reads nothing: safe to call at any time.
    pub unsafe extern "C" fn bytes() -> u32 {
        Self::BYTES as u32
    }

    /// The slot behind `p`, when `p` is not null, aligned, and its size word covers a `TextSlot`; otherwise `None` and nothing but that one word was read.
    ///
    /// # Safety
    /// `p` is null or points at memory that is readable for its own size word and writable for the bytes that word says.
    unsafe fn at<'a>(p: *mut u8) -> Option<&'a mut TextSlot> {
        if p.is_null() || !(p as usize).is_multiple_of(core::mem::align_of::<TextSlot>()) {
            return None;
        }
        if (p as *const u32).read() < Self::BYTES as u32 {
            return None;
        }
        Some(&mut *(p as *mut TextSlot))
    }

    /// Make the page in the slot behind `p`, keeping its size word: 0, or `E_CONTRACT` for a slot that cannot hold it (nothing is written). Making it again resets the page.
    ///
    /// # Safety
    /// As [`Self::at`].
    pub unsafe extern "C" fn init(p: *mut u8) -> i32 {
        match Self::at(p) {
            Some(slot) => {
                slot.page = TextPage::new();
                OK
            }
            None => E_CONTRACT,
        }
    }

    /// # Safety
    /// As [`Self::at`].
    pub unsafe extern "C" fn rows(p: *mut u8, count: u32, fit: u32) {
        if let Some(slot) = Self::at(p) {
            slot.page.set_rows(count as usize, fit as usize);
        }
    }

    /// # Safety
    /// As [`Self::at`].
    pub unsafe extern "C" fn to_top(p: *mut u8) {
        if let Some(slot) = Self::at(p) {
            slot.page.to_top();
        }
    }

    /// # Safety
    /// As [`Self::at`].
    pub unsafe extern "C" fn top(p: *const u8) -> u32 {
        Self::at(p as *mut u8).map_or(0, |slot| slot.page.top() as u32)
    }

    /// # Safety
    /// As [`Self::at`].
    pub unsafe extern "C" fn key(p: *mut u8, now: u32, key: u32, flags: u32) -> u32 {
        Self::at(p).map_or(UI_TEXT_UNHANDLED, |slot| {
            slot.page.key(now, key, flags) as u32
        })
    }

    /// # Safety
    /// As [`Self::at`].
    pub unsafe extern "C" fn turn(p: *mut u8, now: u32, delta: i32, coarse: u32) -> u32 {
        Self::at(p).map_or(UI_TEXT_UNHANDLED, |slot| {
            slot.page.turn(now, delta, coarse != 0) as u32
        })
    }
}

#[cfg(test)]
mod tests;
