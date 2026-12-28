//! Acting on the open MODULES view as a user does, by keys on the fake view pool (runtime/platform/ui/host/tests/c/browser_fake.c), and reading what it shows (tests/c/menu_fake.c): a module is named by the text of its
//! row, since the view sorts them.

use std::ffi::{c_char, c_int, CStr};

extern "C" {
    fn bf_is_open() -> c_int;
    fn bf_views() -> c_int;
    fn bf_top() -> *const c_char;
    fn bf_draw();
    fn bf_drew(text: *const c_char) -> c_int;
    fn bf_key(key: u32, pressed: c_int) -> c_int;
    fn fk_rows() -> c_int;
    fn fk_row(i: c_int) -> *const c_char;
    fn fk_cursor() -> c_int;
    fn fk_panel_rows() -> c_int;
    fn fk_panel_row(i: c_int) -> *const c_char;
    fn fk_info_rows() -> c_int;
    fn fk_info_row(i: c_int) -> *const c_char;
    fn fk_empty() -> *const c_char;
}

/// The logical keys of sdk/include/dk/shared/keys.h.
pub mod keys {
    pub const YES: u32 = 10;
    pub const UP: u32 = 11;
    pub const NO: u32 = 12;
    pub const LEFT: u32 = 13;
    pub const DOWN: u32 = 14;
    pub const RIGHT: u32 = 15;
    pub const PLAY: u32 = 20;
    pub const FUNC: u32 = 17;
}

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: a NUL ended string of the harness
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

pub fn view_open() -> bool {
    unsafe { bf_is_open() == 1 }
}

/// The views open: DIGIKIT's root and what stands over it.
pub fn open_views() -> usize {
    unsafe { bf_views() as usize }
}

/// The id of the top view, empty when none is open.
pub fn top_view() -> String {
    text(unsafe { bf_top() })
}

/// Whether the frame the top view draws holds `text`.
pub fn drew(word: &str) -> bool {
    let t = std::ffi::CString::new(word).expect("no NUL");
    unsafe {
        bf_draw();
        bf_drew(t.as_ptr()) == 1
    }
}

/// YES on row `row` of the DIGIKIT root, from wherever its cursor is.
pub fn pick_root(row: usize) {
    assert_eq!(top_view(), "digikit", "the DIGIKIT root is on top");
    for _ in 0..5 {
        tap_key(keys::UP);
    }
    for _ in 0..row {
        tap_key(keys::DOWN);
    }
    tap_key(keys::YES);
}

/// A key pressed and released; returns whether the view used the press.
pub fn tap_key(key: u32) -> bool {
    let used = unsafe { bf_key(key, 1) };
    unsafe { bf_key(key, 0) };
    used == 1
}

/// The view's rows, top to bottom: `* NAME|STATUS|TAG`.
pub fn view_rows() -> Vec<String> {
    (0..unsafe { fk_rows() })
        .map(|i| text(unsafe { fk_row(i) }))
        .collect()
}

/// The row of module `name`.
pub fn row_of(name: &str) -> String {
    let rows = view_rows();
    let needle = format!("{name}|");
    rows.iter()
        .find(|r| r[2..].starts_with(&needle))
        .unwrap_or_else(|| panic!("no row {name}: {rows:?}"))
        .clone()
}

/// Moves the cursor to module `name` with UP and DOWN.
pub fn go_to(name: &str) {
    let needle = format!("{name}|");
    let at = view_rows()
        .iter()
        .position(|r| r[2..].starts_with(&needle))
        .unwrap_or_else(|| panic!("no row {name}: {:?}", view_rows())) as c_int;
    while unsafe { fk_cursor() } > at {
        tap_key(keys::UP);
    }
    while unsafe { fk_cursor() } < at {
        tap_key(keys::DOWN);
    }
}

/// YES on module `name`.
pub fn yes_on(name: &str) {
    go_to(name);
    tap_key(keys::YES);
}

/// The right panel's rows, empty when no panel is open.
pub fn panel_words() -> Vec<String> {
    (0..unsafe { fk_panel_rows() })
        .map(|i| text(unsafe { fk_panel_row(i) }))
        .collect()
}

/// Opens the right panel on module `name` and returns its rows.
pub fn actions_of(name: &str) -> Vec<String> {
    go_to(name);
    tap_key(keys::RIGHT);
    panel_words()
}

/// Chooses `word` in the right panel of module `name`.
pub fn choose(name: &str, word: &str) {
    let words = actions_of(name);
    let at = words
        .iter()
        .position(|w| w == word)
        .unwrap_or_else(|| panic!("no action {word}: {words:?}"));
    for _ in 0..at {
        tap_key(keys::DOWN);
    }
    tap_key(keys::YES);
}

/// The INFO page's rows as `LABEL VALUE`, empty when it is not open.
pub fn info_rows() -> Vec<String> {
    (0..unsafe { fk_info_rows() })
        .map(|i| text(unsafe { fk_info_row(i) }))
        .collect()
}

/// What the list with no row says.
pub fn empty_text() -> String {
    text(unsafe { fk_empty() })
}
