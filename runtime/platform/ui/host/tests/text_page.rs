//! A text page on core/ui's real menu files (tests/c/menu_detach.c) as a key script: it is a scroll view, never a list with a hidden cursor. The first DOWN moves the page (no dead zone), the
//! page rests with its last row at the bottom and at the top, FUNC moves a screen, the level knob moves it, and NO and the other keys are the firmware's. What the stock paint is told to draw
//! from is read back from the view's scroll word.
use dkrt_sdk::keys;
use dkui_host::session;
use std::ffi::c_int;

extern "C" {
    fn dt_reset();
    fn dt_text_new(i: c_int, rows: c_int);
    fn dt_text_key(i: c_int, panel_code: u32, flags: u32) -> u32;
    fn dt_text_turn(i: c_int, id: u32, delta: i32, coarse: c_int) -> u32;
    fn dt_text_paint(i: c_int) -> u32;
    fn dt_text_cursor(i: c_int) -> u32;
    fn dt_text_paint_cursor() -> u32;
    fn dt_text_set_cursor(i: c_int, row: u32);
    fn dt_text_hook(on: c_int);
    fn dt_text_open() -> *const u8;
    fn dt_text_init_refused(on: c_int);
    fn dt_fail_alloc(n: c_int);
    fn dt_frees() -> c_int;
    fn dt_text_slot_set(i: c_int) -> c_int;
    fn dt_release(i: c_int);
    fn dt_events() -> c_int;
    fn dt_event(i: c_int, word: c_int) -> u32;
    fn dt_stock_keys() -> c_int;
    fn dt_stock_encs() -> c_int;
}

/// Panel codes 10 and up name the logical keys in order (core/input; the harness's `ui_key_of_code`).
const fn code(key: u32) -> u32 {
    key + 9
}
const PRESS: u32 = 1;
const FUNC: u32 = 2;
const RELEASE: u32 = 1 << 4;
const FIT: u32 = 5;
const LEVEL: u32 = 9;

fn page(rows: c_int) -> std::sync::MutexGuard<'static, ()> {
    let g = session();
    unsafe {
        dt_reset();
        dt_text_new(0, rows);
        dt_text_paint(0);
    }
    g
}

fn down() -> u32 {
    unsafe { dt_text_key(0, code(keys::DOWN), PRESS) }
}
fn up() -> u32 {
    unsafe { dt_text_key(0, code(keys::UP), PRESS) }
}
fn top() -> u32 {
    unsafe { dt_text_paint(0) }
}

#[test]
fn the_first_down_moves_the_page_and_it_rests_at_both_ends() {
    let _g = page(9);
    assert_eq!(top(), 0);
    assert_eq!(up(), 1, "UP at the top is taken");
    assert_eq!(top(), 0);
    assert_eq!(down(), 1);
    assert_eq!(top(), 1, "the first press scrolls: no dead zone");
    for _ in 0..10 {
        down();
    }
    assert_eq!(top(), 9 - FIT, "the last row rests at the bottom");
    assert_eq!(down(), 1, "DOWN at the end is taken");
    assert_eq!(top(), 9 - FIT);
    for _ in 0..10 {
        up();
    }
    assert_eq!(top(), 0);
    assert_eq!(
        unsafe { dt_stock_keys() },
        0,
        "no key of the scroll reached the stock handler"
    );
}

#[test]
fn func_moves_a_screen_and_the_paint_shows_no_highlight() {
    let _g = page(20);
    assert_eq!(unsafe { dt_text_key(0, code(keys::DOWN), PRESS | FUNC) }, 1);
    assert_eq!(top(), FIT);
    // the stock paint is told to highlight no row for that one call; the view's cursor word is its own again after it
    assert_eq!(unsafe { dt_text_paint_cursor() }, 0x7fff_ffff);
    assert_eq!(unsafe { dt_text_cursor(0) }, 0, "restored");
    unsafe { dt_text_set_cursor(0, 3) };
    top();
    assert_eq!(
        unsafe { dt_text_cursor(0) },
        3,
        "whatever the stock code left"
    );
}

#[test]
fn the_level_knob_moves_the_page_by_the_list_feel() {
    let _g = page(30);
    // the list's feel: the first counts from rest are swallowed (the event is taken), then a row per detent
    for _ in 0..2 {
        assert_eq!(unsafe { dt_text_turn(0, LEVEL, 6, 0) }, 1);
        assert_eq!(top(), 0);
    }
    assert_eq!(unsafe { dt_text_turn(0, LEVEL, 6, 0) }, 1);
    assert_eq!(top(), 1);
    assert_eq!(unsafe { dt_stock_encs() }, 0);
    // a turn of another encoder is the stock handler's
    unsafe { dt_text_turn(0, 3, 1, 0) };
    assert_eq!(unsafe { dt_stock_encs() }, 1);
}

#[test]
fn no_and_the_other_keys_go_to_the_stock_handler() {
    let _g = page(9);
    unsafe {
        dt_text_key(0, code(keys::NO), RELEASE);
        dt_text_key(0, code(keys::YES), RELEASE);
        assert_eq!(dt_stock_keys(), 2);
    }
    assert_eq!(top(), 0);
}

#[test]
fn a_page_that_fits_does_not_move() {
    let _g = page(3);
    assert_eq!(down(), 1);
    assert_eq!(top(), 0);
}

#[test]
fn a_text_page_with_no_scroll_service_is_refused_and_logged() {
    let _g = session();
    unsafe {
        dt_reset();
        dt_text_hook(0);
        assert!(
            dt_text_open().is_null(),
            "no hook: no page, and no stock list in its place"
        );
        assert_eq!(dt_events(), 1, "the refusal is logged");
        assert_eq!(dt_event(0, 0), u32::from(dkrt_sdk::logk::UI_OPEN_REFUSED));
        assert_eq!(
            dt_event(0, 2),
            7,
            "the call: a text page (UI_OPEN_TEXT_PAGE of refusals.h)"
        );
        assert_eq!(
            dt_event(0, 3) as i32,
            dkrt_sdk::E_NOT_FOUND,
            "the reason the hook gave"
        );
        dt_text_hook(1);
        // the package gives its size but refuses the slot: the slot and the record are given back
        dt_reset();
        dt_text_init_refused(1);
        assert!(dt_text_open().is_null());
        assert_eq!(dt_frees(), 2, "the slot and the record, once each");
        dt_text_init_refused(0);
    }
}

#[test]
fn a_text_page_whose_view_cannot_be_made_gives_back_its_slot() {
    let _g = session();
    unsafe {
        dt_reset();
        assert!(
            !dt_text_open().is_null(),
            "the first open makes the shared parent block"
        );
        dt_reset();
        dt_fail_alloc(3); // the record, the slot, then the view
        assert!(dt_text_open().is_null());
        assert_eq!(
            dt_frees(),
            1,
            "the slot is freed; the record stays for the half-built view"
        );
    }
}

#[test]
fn releasing_a_text_page_frees_its_slot_once() {
    let _g = page(3);
    unsafe {
        let before = dt_frees();
        dt_release(0);
        let after = dt_frees();
        assert!(after > before, "the slot is among the blocks freed");
        assert_eq!(dt_text_slot_set(0), 0, "and the pointer is null");
        dt_release(0);
        assert_eq!(dt_frees(), after, "a second release frees nothing more");
    }
}
