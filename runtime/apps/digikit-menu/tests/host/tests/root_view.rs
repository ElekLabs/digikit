//! The DIGIKIT root view (runtime/apps/digikit-menu/src/pages_view.c over root_screen.c) over the real rows (`RootList`) and a fake module registry, on the fake view pool
//! (runtime/platform/ui/host/tests/c/browser_fake.c). The decisions it owns: what a YES on a module row opens, what a refusal says, and where the cursor is after a page or a change of the rows.
use dkmenu_host::modules_view::{drew, keys, open_views, tap_key, top_view};
use dkmenu_host::session;
use dkmenu_host::with_menu_rows;
use std::ffi::{c_char, c_int, CStr};

extern "C" {
    fn fk_reset();
    fn fk_open_digikit() -> c_int;
    fn fk_popups() -> u32;
    fn fk_popup_title() -> *const c_char;
    fn fk_popup_text() -> *const c_char;
}

const E_BUSY: i32 = -12;
/// The fixed rows above the first module row: ABOUT, HEALTH, MEMORY, MODULES.
const FIXED: usize = 4;

fn root_with(names: &[&str]) -> (std::sync::MutexGuard<'static, ()>, Vec<u32>) {
    let g = session();
    unsafe { fk_reset() };
    let paths = with_menu_rows(|rows| names.iter().map(|n| rows.add(n)).collect());
    assert_eq!(unsafe { fk_open_digikit() }, 0);
    (g, paths)
}

fn down(n: usize) {
    for _ in 0..n {
        tap_key(keys::DOWN);
    }
}

/// The path hash of the page a YES opens now, 0 for none.
fn opens_on_yes() -> u32 {
    let before = with_menu_rows(|rows| rows.opens());
    tap_key(keys::YES);
    with_menu_rows(|rows| {
        if rows.opens() == before {
            0
        } else {
            rows.opened()
        }
    })
}

fn popup() -> (String, String) {
    let text = |p| {
        // SAFETY: the harness's NUL ended record of the last dialog
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    };
    unsafe { (text(fk_popup_title()), text(fk_popup_text())) }
}

#[test]
fn yes_on_a_module_row_opens_that_modules_page() {
    let (_g, paths) = root_with(&["TRACKS", "PROJECTS"]);
    down(FIXED);
    assert!(drew("PROJECTS"), "the list scrolls to the module rows");
    assert_eq!(opens_on_yes(), paths[1], "by name, not in load order");
    assert_eq!(unsafe { fk_popups() }, 0);
}

#[test]
fn a_module_row_shows_its_name_in_capitals() {
    let (_g, _) = root_with(&["Project manager"]);
    down(FIXED);
    assert!(drew("PROJECT MANAGER"));
}

#[test]
fn back_from_a_page_the_cursor_is_on_the_same_row_also_when_rows_came_and_went() {
    let (_g, paths) = root_with(&["MIDDLE", "LAST"]);
    down(FIXED + 1);
    assert!(drew("MIDDLE"));
    assert_eq!(opens_on_yes(), paths[0]);
    // while the page stands over the root, a module comes above the row and another goes
    with_menu_rows(|rows| {
        rows.add("FIRST");
        rows.remove(paths[1]);
    });
    // back: the root draws again
    assert!(drew("FIRST"));
    assert_eq!((open_views(), top_view().as_str()), (1, "digikit"));
    assert_eq!(opens_on_yes(), paths[0]);
}

#[test]
fn a_refusal_says_so_under_the_rows_name() {
    let (_g, _) = root_with(&["Tracks"]);
    with_menu_rows(|rows| rows.refuse(E_BUSY));
    drew("TRACKS");
    down(FIXED);
    tap_key(keys::YES);
    assert_eq!(unsafe { fk_popups() }, 1);
    assert_eq!(popup(), ("TRACKS".into(), "BUSY".into()));
    assert_eq!(top_view(), "digikit");
}

#[test]
fn a_row_that_went_after_the_draw_opens_nothing_and_says_nothing() {
    let (_g, paths) = root_with(&["TRACKS"]);
    down(FIXED);
    assert!(drew("TRACKS"));
    with_menu_rows(|rows| rows.remove(paths[0]));
    assert_eq!(opens_on_yes(), 0);
    assert_eq!(unsafe { fk_popups() }, 0);
    assert!(!drew("TRACKS"), "the rows are read again");
}
