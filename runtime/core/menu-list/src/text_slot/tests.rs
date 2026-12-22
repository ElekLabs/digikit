use super::*;
use dkrt_sdk::{keys, UI_TEXT_CONSUMED, UI_TEXT_MOVED};

const DOWN: u32 = 1;

/// What core/ui's slot is on the host: pointer aligned (`uintptr_t text[]`).
#[derive(Clone, PartialEq, Debug)]
struct Slot([u64; 16]);

impl Slot {
    fn ptr(&mut self) -> *mut u8 {
        self.0.as_mut_ptr() as *mut u8
    }
    fn size_word(&self) -> u32 {
        self.0[0] as u32
    }
}

/// A slot of `bytes` bytes of 0xAA (so that a write shows) whose size word is `size`.
fn slot(bytes: usize, size: u32) -> Slot {
    assert!(bytes <= core::mem::size_of::<Slot>());
    let mut m = Slot([0xaaaa_aaaa_aaaa_aaaa; 16]);
    m.0[0] = (m.0[0] & !0xffff_ffff) | size as u64;
    m
}

fn page(count: u32, fit: u32) -> Slot {
    let mut m = slot(UI_TEXT_SLOT_BYTES as usize, UI_TEXT_SLOT_BYTES);
    unsafe {
        assert_eq!(TextSlot::init(m.ptr()), OK);
        TextSlot::rows(m.ptr(), count, fit);
    }
    m
}

#[test]
fn a_too_small_slot_is_refused_before_anything_is_written() {
    for size in [0, 4, TextSlot::BYTES as u32 - 4] {
        let mut m = slot(UI_TEXT_SLOT_BYTES as usize, size);
        let before = m.clone();
        let p = m.ptr();
        unsafe {
            assert_eq!(TextSlot::init(p), E_CONTRACT, "size {size}");
            TextSlot::rows(p, 9, 5);
            TextSlot::to_top(p);
            assert_eq!(TextSlot::key(p, 0, keys::DOWN, DOWN), UI_TEXT_UNHANDLED);
            assert_eq!(TextSlot::turn(p, 0, 6, 0), UI_TEXT_UNHANDLED);
            assert_eq!(TextSlot::top(p), 0);
        }
        assert_eq!(m, before, "size {size}: the slot is untouched");
    }
    unsafe {
        assert_eq!(TextSlot::init(core::ptr::null_mut()), E_CONTRACT);
        assert_eq!(TextSlot::top(core::ptr::null()), 0);
    }
}

#[test]
fn the_first_press_moves_the_page_and_it_rests_at_both_ends() {
    let mut m = page(9, 5);
    let p = m.ptr();
    unsafe {
        assert_eq!(
            TextSlot::key(p, 0, keys::UP, DOWN),
            UI_TEXT_CONSUMED,
            "up at the top"
        );
        assert_eq!(TextSlot::key(p, 0, keys::DOWN, DOWN), UI_TEXT_MOVED);
        assert_eq!(TextSlot::top(p), 1, "no dead zone: the first press scrolls");
        for _ in 0..10 {
            TextSlot::key(p, 0, keys::DOWN, DOWN);
        }
        assert_eq!(TextSlot::top(p), 4, "the last row rests at the bottom");
        assert_eq!(TextSlot::key(p, 0, keys::DOWN, DOWN), UI_TEXT_CONSUMED);
    }
    assert_eq!(
        m.size_word(),
        UI_TEXT_SLOT_BYTES,
        "the size word is core/ui's: init and the calls leave it"
    );
}

#[test]
fn set_rows_keeps_the_top_and_init_resets_the_page() {
    let mut m = page(30, 5);
    let p = m.ptr();
    unsafe {
        for _ in 0..12 {
            TextSlot::key(p, 0, keys::DOWN, DOWN);
        }
        TextSlot::rows(p, 30, 5);
        assert_eq!(
            TextSlot::top(p),
            12,
            "a draw with the same rows does not move the page"
        );
        TextSlot::rows(p, 10, 5);
        assert_eq!(
            TextSlot::top(p),
            5,
            "fewer rows: the last row at the bottom"
        );
        TextSlot::to_top(p);
        assert_eq!(TextSlot::top(p), 0);
        TextSlot::rows(p, 30, 5);
        TextSlot::key(p, 0, keys::DOWN, DOWN);
        assert_eq!(TextSlot::init(p), OK, "making the page again is safe");
        assert_eq!(TextSlot::top(p), 0);
    }
}
