//! The MODULES browser view (runtime/apps/digikit-menu/src/browser_view.c) over the real model (`dkrt-menu-list`) and the real design-system components, on a canvas that records its text
//! (tests/c/browser_fake.c). The decisions it owns: which module the cursor is on after a key, what a YES does, what the screen says about a module, and that every way of closing gives the memory back.
use dkui_host::driver::*;
use dkui_host::*;
use std::ffi::{c_char, c_int, CStr, CString};

extern "C" {
    fn fk_reset();
    fn fk_add(path: *const c_char, flags: u32, arena: u32, fx_slots: u32, machines: u32);
    fn fk_select(path: *const c_char);
    fn fk_open_digikit() -> c_int;
    fn fk_open_browser();
    fn fk_debug(on: c_int);
    fn fk_tick(i: c_int) -> c_int;
    fn bf_fail_open(on: c_int);
    fn bf_is_open() -> c_int;
    fn bf_opens() -> c_int;
    fn bf_closed() -> c_int;
    fn bf_system_close();
    fn bf_draw();
    fn bf_texts() -> c_int;
    fn bf_text(i: c_int) -> *const c_char;
    fn bf_text_font(i: c_int) -> c_int;
    fn bf_blits() -> c_int;
    fn bf_key(key: u32, pressed: c_int) -> c_int;
    fn bf_turn(delta: i32) -> c_int;
    fn bh_live() -> i64;
}

const COMPAT: u32 = 1;
const NEEDS: u32 = 2;
const LOADED: u32 = 4;
const OK: u32 = COMPAT | NEEDS;
const KB: u32 = 1024;
const MODULES: usize = 3;
// the logical keys of sdk/include/dk/shared/keys.h
const KEY_YES: u32 = 10;
const KEY_UP: u32 = 11;
const KEY_NO: u32 = 12;
const KEY_DOWN: u32 = 14;
const KEY_FUNC: u32 = 17;

fn add(path: &str, flags: u32, arena_kb: u32, fx_slots: u32, machines: u32) {
    let p = CString::new(path).unwrap();
    unsafe { fk_add(p.as_ptr(), flags, arena_kb * KB, fx_slots, machines) }
}

/// Three modules, in file order not name order: a machine, a tool and an effect that is loaded and saved.
fn card() {
    add("modules/wave.dkm", OK, 20, 0, 1);
    add("modules/seq.dkm", OK, 20, 0, 0);
    add("modules/gain-fx.dkm", OK | LOADED, 100, 1, 0);
    let saved = CString::new("modules/gain-fx.dkm").unwrap();
    unsafe { fk_select(saved.as_ptr()) }
}

fn session_on_modules() -> std::sync::MutexGuard<'static, ()> {
    let g = session();
    unsafe { fk_reset() };
    g
}

fn open_modules() {
    assert_eq!(unsafe { fk_open_digikit() }, 0);
    press_yes(MODULES);
    assert_eq!(title(), "MODULES");
}

/// The text drawn in the last frame, in the order it was drawn.
fn frame() -> Vec<(String, c_int)> {
    unsafe {
        bf_draw();
        (0..bf_texts())
            .map(|i| {
                (
                    CStr::from_ptr(bf_text(i)).to_string_lossy().into_owned(),
                    bf_text_font(i),
                )
            })
            .collect()
    }
}

/// The name of the module in the tall block: the one text in the large font.
fn on_cursor() -> String {
    let big: Vec<_> = frame().into_iter().filter(|t| t.1 == 1).collect();
    assert_eq!(big.len(), 1, "one name in the block: {big:?}");
    big[0].0.clone()
}

fn has(text: &str) -> bool {
    frame().iter().any(|t| t.0 == text)
}

/// The press of a key.
fn key(k: u32) -> c_int {
    unsafe { bf_key(k, 1) }
}

/// A key pressed and released: what the list acts on for YES and NO.
fn tap(k: u32) -> c_int {
    let pressed = unsafe { bf_key(k, 1) };
    assert_eq!(
        pressed,
        unsafe { bf_key(k, 0) },
        "the release is the view's too"
    );
    pressed
}

#[test]
fn the_view_opens_on_the_first_module_by_name_and_shows_what_the_menu_knows() {
    let _g = session_on_modules();
    card();
    open_modules();
    unsafe { fk_open_browser() };
    assert_eq!(unsafe { bf_is_open() }, 1);
    // name order, not file order: GAIN-FX first, the status of a loaded module and its kind in words
    assert_eq!(on_cursor(), "GAIN-FX");
    assert!(
        has("LOADED") && has("FX") && has("MODULES"),
        "{:?}",
        frame()
    );
    // the next module as a compact row with its kind tag
    assert!(has("SEQ") && has("TOOL"), "{:?}", frame());
}

#[test]
fn the_cursor_moves_by_key_and_by_encoder_with_the_stock_feel_and_stops_at_the_ends() {
    let _g = session_on_modules();
    card();
    open_modules();
    unsafe { fk_open_browser() };
    assert_eq!(key(KEY_UP), 1);
    assert_eq!(on_cursor(), "GAIN-FX");
    assert_eq!(key(KEY_DOWN), 1);
    assert_eq!(on_cursor(), "SEQ");
    // a knob at rest swallows its first counts (the stock dead zone); then 6 counts are one row
    assert_eq!(unsafe { bf_turn(600) }, 1);
    assert_eq!(unsafe { bf_turn(6) }, 1);
    assert_eq!(on_cursor(), "WAVE");
    assert_eq!(unsafe { bf_turn(600) }, 1);
    assert_eq!(unsafe { bf_turn(6) }, 1);
    assert_eq!(on_cursor(), "WAVE", "the last row");
    assert_eq!(unsafe { bf_turn(-600) }, 1);
    assert_eq!(unsafe { bf_turn(-6) }, 1);
    assert_eq!(on_cursor(), "SEQ");
}

#[test]
fn yes_checks_the_module_under_the_cursor_and_the_screen_follows() {
    let _g = session_on_modules();
    card();
    open_modules();
    unsafe { fk_open_browser() };
    key(KEY_DOWN); // SEQ, file index 1
    assert_eq!(unsafe { fk_tick(1) }, 0);
    assert_eq!(key(KEY_YES), 1, "the press is taken, nothing acts yet");
    assert_eq!(unsafe { fk_tick(1) }, 0);
    unsafe { bf_key(KEY_YES, 0) };
    assert_eq!(
        unsafe { fk_tick(1) },
        1,
        "YES acts on its release: the menu's own tick changed"
    );
    assert!(
        has("WILL LOAD"),
        "a checked module that is not loaded says so"
    );
    assert_eq!(on_cursor(), "SEQ", "the cursor stays on the module");
    // with the cursor above it, SEQ is a compact row and its check is a blit; unchecked, the same frame has one blit fewer
    key(KEY_UP);
    frame();
    let checked = unsafe { bf_blits() };
    key(KEY_DOWN);
    tap(KEY_YES);
    assert_eq!(unsafe { fk_tick(1) }, 0);
    assert!(!has("WILL LOAD"));
    key(KEY_UP);
    frame();
    assert_eq!(unsafe { bf_blits() } + 1, checked);
}

#[test]
fn a_module_that_does_not_fit_is_refused_as_on_the_stock_list() {
    let _g = session_on_modules();
    add("modules/huge.dkm", OK, 900, 0, 1);
    open_modules();
    unsafe { fk_open_browser() };
    assert!(has("TOO BIG"));
    tap(KEY_YES);
    assert_eq!(unsafe { fk_tick(0) }, 0, "refused: not checked");
    assert!(dialog().is_some(), "the stock dialog says why");
}

#[test]
fn no_closes_the_view_and_gives_every_block_back() {
    let _g = session_on_modules();
    card();
    open_modules();
    let before = unsafe { bh_live() };
    unsafe { fk_open_browser() };
    assert_eq!(
        unsafe { bh_live() },
        before + 2,
        "the model and the view's rows"
    );
    assert_eq!(key(KEY_NO), 1, "the press is taken");
    assert_eq!(unsafe { bf_is_open() }, 1);
    unsafe { bf_key(KEY_NO, 0) };
    assert_eq!((unsafe { bf_is_open() }, unsafe { bf_closed() }), (0, 1));
    assert_eq!(unsafe { bh_live() }, before);
}

#[test]
fn a_close_by_the_system_gives_every_block_back_too() {
    let _g = session_on_modules();
    card();
    open_modules();
    let before = unsafe { bh_live() };
    unsafe { fk_open_browser() };
    unsafe { bf_system_close() };
    assert_eq!(unsafe { bh_live() }, before);
    // and the view can open again
    unsafe { fk_open_browser() };
    assert_eq!(unsafe { bf_is_open() }, 1);
}

#[test]
fn opening_twice_changes_nothing_and_a_refused_open_leaks_nothing() {
    let _g = session_on_modules();
    card();
    open_modules();
    let before = unsafe { bh_live() };
    unsafe { fk_open_browser() };
    unsafe { fk_open_browser() };
    assert_eq!(unsafe { bf_opens() }, 1);
    assert_eq!(unsafe { bh_live() }, before + 2);
    tap(KEY_NO);
    unsafe { bf_fail_open(1) };
    unsafe { fk_open_browser() };
    assert_eq!(unsafe { bf_is_open() }, 0);
    assert_eq!(
        unsafe { bh_live() },
        before,
        "the blocks of the failed open are given back"
    );
}

#[test]
fn other_keys_pass_on_and_an_empty_card_draws_its_message() {
    let _g = session_on_modules();
    open_modules();
    unsafe { fk_open_browser() };
    assert_eq!(key(KEY_FUNC), 0, "not the view's key");
    assert_eq!(key(KEY_YES), 0, "YES with no row is not the list's");
    assert!(has("NO MODULES"));
}

#[test]
fn the_panel_offers_the_browser_only_with_the_debug_module() {
    let _g = session_on_modules();
    card();
    open_modules();
    press_right(0);
    assert_eq!(render(), ["LOAD", "INFO"]);
    press_no();
    unsafe { fk_debug(1) };
    press_right(0);
    assert_eq!(render(), ["LOAD", "INFO", "BROWSER"]);
    choose_panel_row(2);
    assert_eq!(unsafe { bf_is_open() }, 1, "the row opens the view");
}

#[test]
fn a_module_with_an_unmet_service_need_is_not_in_the_view() {
    const UNMET: u32 = 32;
    let _g = session_on_modules();
    add("modules/needs-svc.dkm", OK | UNMET, 20, 0, 0);
    add("modules/plain.dkm", OK, 20, 0, 0);
    open_modules();
    unsafe { fk_open_browser() };
    assert_eq!(on_cursor(), "PLAIN");
    assert!(!has("NEEDS-SVC"), "{:?}", frame());
    // the only listed module is the last row: the cursor cannot reach the hidden one
    key(KEY_DOWN);
    assert_eq!(on_cursor(), "PLAIN");
}
