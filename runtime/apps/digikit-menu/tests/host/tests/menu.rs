//! The logic of core/digikit-menu on the fake <dk/platform/ui.h>: the menu's own C source (runtime/apps/digikit-menu/tests/host/tests/c/menu_fake.c) with a fake runtime.
use dkmenu_host::driver::*;
use dkmenu_host::modules_view::*;
use dkmenu_host::*;
use dkrt_sdk::E_BUSY;
use std::ffi::{c_char, c_int, CStr, CString};

extern "C" {
    fn fk_reset();
    fn bf_draw();
    fn fk_add(path: *const c_char, flags: u32, arena: u32, fx_slots: u32, machines: u32);
    fn fk_name(name: *const c_char);
    fn fk_select(path: *const c_char);
    fn fk_scan_result(r: c_int);
    fn fk_full(full: u32);
    fn fk_selection_get_result(r: c_int);
    fn fk_boot_safe();
    fn bf_system_close();
    fn bf_texts() -> c_int;
    fn bf_text(i: c_int) -> *const c_char;
    fn fk_loaded(path: *const c_char, name: *const c_char);
    fn fk_loaded_menu(path: *const c_char, name: *const c_char);
    fn fk_settings_runs() -> c_int;
    fn fk_settings_acts() -> c_int;
    fn fk_restart_result(r: c_int);
    fn fk_open_digikit() -> c_int;
    fn fk_restarts() -> c_int;
    fn fk_selection_sets() -> c_int;
    fn fk_set_count() -> c_int;
    fn fk_set_path(i: c_int) -> *const c_char;
    fn fk_flushes() -> c_int;
    fn fk_puts() -> c_int;
    fn fk_tick(i: c_int) -> c_int;
    fn fk_holder(file: *const c_char, units: u32);
    fn fk_boot_full(k: c_int);
    fn fk_live_script(i: c_int, queue_result: c_int, job_result: c_int);
    fn fk_live_waits(n: c_int);
    fn fk_poll();
    fn fk_poll_on() -> c_int;
    fn fk_live_calls() -> c_int;
    fn fk_live_op(i: c_int) -> c_int;
    fn fk_live_path(i: c_int) -> *const c_char;
    fn fk_boot_needs(k: c_int, name: *const c_char);
    fn fk_boot_held(k: c_int);
    fn fk_set_handle(k: c_int) -> usize;
    fn fk_say_poll();
    fn fk_say_twice();
    fn fk_boot_rename(k: c_int, name: *const c_char);
    fn fk_boot_count(n: u32);
    fn fk_poll_slots(n: c_int);
    fn fk_settings_poll();
    fn fk_set_open(k: c_int) -> c_int;
    fn fk_menu_held() -> c_int;
    fn fk_unload_module(path: *const c_char);
    fn fk_set_refresh(k: c_int);
}

// dkrt_live ops
const LIVE_LOAD: c_int = 1;
const LIVE_UNLOAD: c_int = 2;
const LIVE_MORE: c_int = 0x80;

/// UI-loop passes until the batch has ended (the callback removes itself).
fn poll_until_idle() {
    for _ in 0..200 {
        if unsafe { fk_poll_on() } == 0 {
            return;
        }
        unsafe { fk_poll() };
    }
    panic!("the live batch did not end");
}

fn live_call(i: c_int) -> (c_int, String) {
    unsafe { (fk_live_op(i), cstr(fk_live_path(i))) }
}

const COMPAT: u32 = 1;
const NEEDS: u32 = 2;
const LOADED: u32 = 4;
const LOADING: u32 = 8;
const OK: u32 = COMPAT | NEEDS;
const KB: u32 = 1024;
// the rows of the DIGIKIT menu
const MEMORY: usize = 2;
const MODULES: usize = 3;

fn add(path: &str, flags: u32, arena_kb: u32, fx_slots: u32, machines: u32) {
    let p = CString::new(path).unwrap();
    unsafe { fk_add(p.as_ptr(), flags, arena_kb * KB, fx_slots, machines) }
}

fn select(path: &str) {
    let p = CString::new(path).unwrap();
    unsafe { fk_select(p.as_ptr()) }
}

fn loaded(path: &str, name: &str) {
    let (p, n) = (CString::new(path).unwrap(), CString::new(name).unwrap());
    unsafe { fk_loaded(p.as_ptr(), n.as_ptr()) }
}

/// A loaded module that has a menu function.
fn loaded_menu(path: &str, name: &str) {
    let (p, n) = (CString::new(path).unwrap(), CString::new(name).unwrap());
    unsafe { fk_loaded_menu(p.as_ptr(), n.as_ptr()) }
}

fn cstr(p: *const c_char) -> String {
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// A fresh session with DIGIKIT open. Fill the fake store first with `store`.
fn digikit() -> std::sync::MutexGuard<'static, ()> {
    let g = session();
    unsafe { fk_reset() };
    g
}

fn open_digikit() {
    assert_eq!(unsafe { fk_open_digikit() }, 0);
}

/// Opens MODULES from the DIGIKIT root (opened first when it is not).
fn open_modules() {
    if open_views() == 0 {
        open_digikit();
    }
    pick_root(MODULES);
    assert!(view_open(), "the browser view");
}

/// The texts ABOUT draws, opened from the root, paged to its end by DOWN and closed again. A label and its value are two texts.
fn about() -> Vec<String> {
    if open_views() == 0 {
        open_digikit();
    }
    pick_root(0);
    let mut all = Vec::new();
    for _ in 0..20 {
        unsafe {
            bf_draw();
            all.extend((0..bf_texts()).map(|i| cstr(bf_text(i))));
        }
        tap_key(keys::DOWN);
    }
    leave();
    all
}

/// NO at the list: closes the view, or asks.
fn leave() {
    assert!(tap_key(keys::NO), "NO is the view's");
}

/// Three modules: a tool, an effect (loaded) and a machine too big for the arena.
fn store_of_three() {
    add("modules/tool.dkm", OK, 20, 0, 0);
    add("modules/gain-fx.dkm", OK | LOADED, 100, 1, 0);
    add("modules/huge.dkm", OK, 900, 0, 1);
}

#[test]
fn digikit_menu_rows() {
    let _g = digikit();
    open_digikit();
    assert_eq!(top_view(), "digikit");
    for word in ["DIGIKIT", "ABOUT", "HEALTH", "MEMORY", "MODULES"] {
        assert!(drew(word), "{word}");
    }
    assert!(!drew("SAFE"));
    leave();
    assert_eq!(open_views(), 0, "NO leaves DIGIKIT");
}

/// The MEMORY page over the fake CAPACITY pools (`menu_fake.c`): the heap (no limit) and the staging buffer (no label) have no row; the DSP area is over its limit and reads 100%.
#[test]
fn memory_page_rows_follow_the_capacity_pools() {
    let _g = digikit();
    open_digikit();
    pick_root(MEMORY);
    assert_eq!(top_view(), "page");
    for word in [
        "MEMORY", "CPU", "25%", "DSP", "100%", "MACH", "3/8", "MODS", "12", "FREE", "512 K",
    ] {
        assert!(drew(word), "{word}");
    }
    leave();
    assert_eq!(top_view(), "digikit");
}

#[test]
fn modules_has_one_row_per_file_in_name_order_with_its_kind() {
    let _g = digikit();
    store_of_three();
    loaded("modules/gain-fx.dkm", "test/gain-fx");
    select("modules/gain-fx.dkm");
    open_modules();
    // the check mark starts from the saved selection; a module too big to fit says so
    assert_eq!(
        view_rows(),
        ["* GAIN-FX|LOADED|FX", "  HUGE|TOO BIG|SYN", "  TOOL||TOOL"]
    );
}

#[test]
fn a_saved_module_that_did_not_load_reads_not_loaded_with_its_check_off() {
    let _g = digikit();
    add("modules/tool.dkm", OK, 20, 0, 0); // selected, not loaded
    add("modules/gain-fx.dkm", OK | LOADED, 100, 1, 0);
    select("modules/tool.dkm");
    select("modules/gain-fx.dkm");
    open_modules();
    assert_eq!(row_of("TOOL"), "  TOOL|NOT LOADED|TOOL");
    // YES unticks it and the next YES ticks it again
    yes_on("TOOL");
    assert_eq!(unsafe { fk_tick(0) }, 0);
    assert_eq!(row_of("TOOL"), "  TOOL||TOOL");
    yes_on("TOOL");
    assert_eq!(unsafe { fk_tick(0) }, 1);
    assert_eq!(row_of("TOOL"), "  TOOL|NOT LOADED|TOOL");
}

#[test]
fn safe_mode_says_so_at_the_foot_and_the_saved_modules_read_not_loaded() {
    let _g = digikit();
    add("modules/tool.dkm", OK, 20, 0, 0);
    add("modules/gain-fx.dkm", OK, 100, 1, 0);
    select("modules/tool.dkm");
    unsafe { fk_boot_safe() };
    open_digikit();
    dismiss_message(); // the safe-mode notice
    pick_root(MODULES + 1); // below the SAFE row
    assert!(view_open());
    assert_eq!(view_rows(), ["  GAIN-FX||FX", "  TOOL|NOT LOADED|TOOL"]);
    assert!(drew("SAFE MODE"), "the bar at the foot");
    assert!(!drew("FILTER"), "no filter is on");
}

#[test]
fn the_text_of_an_empty_card_and_of_each_store_error() {
    for (scan, selection, want) in [
        (0, 0, "NO MODULES ON CARD"),
        (-1, 0, "NO STORE"),
        (-3, 0, "STORE READ ERROR"),
        (-2, 0, "BAD STORE"),
        (E_BUSY, 0, "STORE BUSY"),
        (0, -3, "STORE READ ERROR"),
        (0, E_BUSY, "STORE BUSY"),
    ] {
        let _g = digikit();
        unsafe {
            fk_scan_result(scan);
            fk_selection_get_result(selection);
        }
        open_modules();
        assert_eq!(empty_text(), want, "scan {scan}, selection {selection}");
        // a read error or a busy store may hide modules; no store and a bad one are states of their own
        let partial = scan == -3 || scan == E_BUSY;
        assert_eq!(drew("MAY NOT SHOW ALL"), partial, "scan {scan}");
        leave();
        assert!(!view_open());
    }
}

#[test]
fn a_selection_that_cannot_be_read_hides_the_rows_of_a_card_that_has_modules() {
    let _g = digikit();
    store_of_three();
    unsafe { fk_selection_get_result(-3) };
    open_modules();
    assert_eq!(view_rows(), [""; 0]);
    assert_eq!(empty_text(), "STORE READ ERROR");
    leave();
    assert!(!view_open() && dialog().is_none());
}

#[test]
fn a_module_whose_dsp_part_still_loads_reads_loading() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADING, 20, 0, 0);
    select("modules/tool.dkm");
    open_modules();
    assert_eq!(row_of("TOOL"), "* TOOL|LOADING|LOADING");
}

#[test]
fn unticking_a_module_takes_the_too_big_word_off_the_others() {
    let _g = digikit();
    add("modules/a.dkm", OK, 300, 0, 1);
    add("modules/b.dkm", OK, 300, 0, 1);
    open_modules();
    yes_on("A");
    assert_eq!(row_of("B"), "  B|TOO BIG|SYN");
    yes_on("A");
    assert_eq!(row_of("B"), "  B||SYN");
}

#[test]
fn yes_toggles_the_mark_and_nothing_is_saved_yet() {
    let _g = digikit();
    store_of_three();
    select("modules/gain-fx.dkm"); // loaded and saved
    open_modules();
    yes_on("TOOL");
    assert_eq!(unsafe { fk_tick(0) }, 1);
    assert_eq!(row_of("TOOL"), "* TOOL|WILL LOAD|TOOL");
    yes_on("TOOL");
    assert_eq!(unsafe { fk_tick(0) }, 0);
    assert_eq!(unsafe { fk_selection_sets() }, 0);
}

#[test]
fn a_module_that_does_not_fit_is_refused_with_a_message() {
    let _g = digikit();
    store_of_three();
    select("modules/gain-fx.dkm"); // loaded and saved
    open_modules();
    yes_on("HUGE");
    assert_eq!(unsafe { fk_tick(2) }, 0);
    let (kind, title, text, _) = dialog().expect("a dialog");
    assert_eq!(kind, DialogKind::Message);
    assert_eq!(title, "HUGE DOES NOT FIT");
    assert_eq!(text, "CPU 900K > 412K FREE");
    // it is a notice: either key closes it and changes nothing
    dismiss_message();
    assert!(dialog().is_none());
    leave();
    assert!(!view_open(), "no changes pending: NO went back at once");
}

/// The INFO page names who has a resource only where the live ledger refused (RESULT; the holder is the package's, `dkm_holder`): the FITS answer is of the ticked set, which
/// the live ledger does not hold. The longest text is whole: a label of 4 characters, a name cut at 16 and 6 digits, the 47 characters of a value (no pool of a service holds more).
#[test]
fn only_a_refusal_of_the_live_ledger_names_who_has_the_resource() {
    let _g = digikit();
    store_of_three();
    select("modules/huge.dkm");
    let file = CString::new("digikit/abcdefghijklmnop").unwrap();
    unsafe {
        fk_holder(file.as_ptr(), 999_999);
        fk_boot_full(0);
    }
    open_modules();
    choose("HUGE", "INFO");
    let rows = info_rows();
    for want in [
        "FITS NO: CPU 900K > 512K FREE",
        "RESULT REFUSED FULL MACH, ABCDEFGHIJKLMNOP USES 999999",
    ] {
        assert!(rows.iter().any(|r| r == want), "{rows:?}");
    }
}

#[test]
fn a_module_whose_path_cannot_be_saved_is_refused_when_ticked() {
    let _g = digikit();
    add(
        "modules/a-name-that-does-not-fit-a-path-of-the-selection.dkm",
        OK,
        10,
        0,
        1,
    );
    open_modules();
    yes_on("A-NAME-THAT-DOES-NOT-FIT-A-PATH-OF-THE-SELECTION");
    assert_eq!(unsafe { fk_tick(0) }, 0);
    let (_, _, text, _) = dialog().expect("a dialog");
    assert_eq!(text, "PATH TOO LONG");
}

#[test]
fn a_store_with_more_modules_than_the_list_holds_opens_and_says_so() {
    let _g = digikit();
    store_of_three();
    unsafe { fk_full(1) };
    open_modules();
    assert_eq!(unsafe { fk_tick(0) }, 0);
    assert!(dialog().is_none());
    assert!(drew("MAY NOT SHOW ALL"), "the bar at the foot");
}

#[test]
fn a_module_is_named_by_its_header_and_else_by_its_file() {
    let _g = digikit();
    add("modules/fx/digikit-huge.dkm", OK, 600, 0, 1);
    let name = CString::new("Huge echo").unwrap();
    unsafe { fk_name(name.as_ptr()) };
    add("modules/fx/digikit-old.dkm", OK, 600, 0, 1);
    open_modules();
    yes_on("HUGE ECHO");
    assert_eq!(dialog().expect("a dialog").1, "HUGE ECHO DOES NOT FIT");
    dismiss_message();
    yes_on("DIGIKIT-OLD");
    assert_eq!(dialog().expect("a dialog").1, "DIGIK~-OLD DOES NOT FIT");
}

#[test]
fn a_header_name_with_a_slash_is_one_name_in_the_dialogs() {
    let _g = digikit();
    add("modules/fx/digikit-huge.dkm", OK, 600, 0, 1);
    let name = CString::new("Dry/Wet").unwrap();
    unsafe { fk_name(name.as_ptr()) };
    open_modules();
    yes_on("DRY/WET");
    assert_eq!(dialog().expect("a dialog").1, "DRY/WET DOES NOT FIT");
}

#[test]
fn a_module_this_runtime_does_not_load_reads_not_compatible_and_keeps_its_kind() {
    let _g = digikit();
    add("modules/fx/digikit-old.dkm", NEEDS, 100, 1, 0);
    open_modules();
    assert!(drew("NOT COMPATIBLE"), "the status of the block");
    assert!(!drew("TOO BIG"));
    assert!(drew("FX"), "its kind");
}

#[test]
fn fit_counts_what_is_checked_already() {
    let _g = digikit();
    add("modules/a.dkm", OK, 300, 0, 1);
    add("modules/b.dkm", OK, 300, 0, 1);
    open_modules();
    yes_on("A");
    assert!(dialog().is_none());
    yes_on("B"); // 300K + 300K > 512K
    let (_, title, _, _) = dialog().expect("a dialog");
    assert_eq!(title, "B DOES NOT FIT");
    dismiss_message();
    // unchecking the first makes room
    yes_on("A");
    yes_on("B");
    assert!(dialog().is_none());
    assert_eq!((unsafe { fk_tick(0) }, unsafe { fk_tick(1) }), (0, 1));
}

#[test]
fn a_module_for_another_runtime_is_not_compatible() {
    let _g = digikit();
    add("modules/foreign.dkm", NEEDS, 10, 0, 1);
    open_modules();
    yes_on("FOREIGN");
    assert_eq!(unsafe { fk_tick(0) }, 0);
    let (_, title, text, _) = dialog().expect("a dialog");
    assert_eq!(title, "FOREIGN NOT COMPATIBLE");
    assert_eq!(text, "WRONG DEVICE OR RUNTIME");
}

#[test]
fn the_right_panel_loads_and_unloads_as_yes_does() {
    let _g = digikit();
    store_of_three();
    loaded("modules/gain-fx.dkm", "test/gain-fx");
    select("modules/gain-fx.dkm");
    open_modules();
    assert_eq!(actions_of("TOOL"), ["LOAD", "INFO"]);
    tap_key(keys::LEFT);
    choose("TOOL", "LOAD");
    assert_eq!(unsafe { fk_tick(0) }, 1);
    assert_eq!(actions_of("TOOL"), ["UNLOAD", "INFO"]);
    tap_key(keys::LEFT);
    choose("GAIN-FX", "UNLOAD");
    assert_eq!(unsafe { fk_tick(1) }, 0);
    // LOAD on a module that does not fit is refused as YES is
    choose("HUGE", "LOAD");
    assert_eq!(dialog().unwrap().1, "HUGE DOES NOT FIT");
}

#[test]
fn a_loaded_module_with_a_menu_gets_settings_in_the_right_panel() {
    let _g = digikit();
    store_of_three();
    loaded_menu("modules/tool.dkm", "digikit/tool");
    loaded("modules/gain-fx.dkm", "test/gain-fx");
    select("modules/tool.dkm");
    select("modules/gain-fx.dkm");
    open_modules();
    // only the module with a menu function has the row
    assert_eq!(actions_of("TOOL"), ["UNLOAD", "SETTINGS...", "INFO"]);
    tap_key(keys::LEFT);
    assert_eq!(actions_of("GAIN-FX"), ["UNLOAD", "INFO"]);
    tap_key(keys::LEFT);
    // a module that is in the store but not loaded has none
    assert_eq!(actions_of("HUGE"), ["LOAD", "INFO"]);
    tap_key(keys::LEFT);
    // the module's menu function runs only when the user opens SETTINGS..., and again at each open
    assert_eq!(unsafe { fk_settings_runs() }, 0);
    choose("TOOL", "SETTINGS...");
    assert_eq!(title(), "TOOL"); // the module name without its author
    assert!(is_wide(), "module settings use the full-width page");
    assert_eq!(render(), ["HELD 0", "RELEASE"]);
    assert_eq!(unsafe { fk_settings_runs() }, 1);
    press_yes(1);
    assert_eq!(unsafe { fk_settings_acts() }, 1);
    press_no();
    choose("TOOL", "SETTINGS...");
    assert_eq!(unsafe { fk_settings_runs() }, 2);
    assert_eq!(depth(), 1); // the settings, over the view
    assert!(view_open(), "the view stays under the page");
}

#[test]
fn a_module_settings_page_has_the_full_name_as_its_title() {
    let _g = digikit();
    store_of_three();
    loaded_menu("modules/tool.dkm", "digikit/a-long-module-name-here");
    select("modules/tool.dkm");
    open_modules();
    choose("TOOL", "SETTINGS...");
    // no cut to a few characters: the wide title bar holds the whole name (the firmware cuts it only past about 28)
    assert_eq!(title(), "A-LONG-MODULE-NAME-HERE");
    assert_eq!(render(), ["HELD 0", "RELEASE"]);
    assert!(is_wide());
    // leaving it is back on the view below
    press_no();
    assert_eq!((depth(), top_view().as_str()), (0, "modules"));
}

#[test]
fn info_shows_the_facts_of_a_module() {
    let _g = digikit();
    store_of_three();
    open_modules();
    choose("TOOL", "INFO");
    let r = info_rows();
    assert!(r.contains(&"VERSION 0.1.0".to_string()), "{r:?}");
    assert!(r.contains(&"SIZE 20K".to_string()), "{r:?}");
    assert!(r.contains(&"FITS YES".to_string()), "{r:?}");
    assert_eq!(r.last().unwrap(), "STATUS NOT LOADED");
}

#[test]
fn a_module_held_until_a_restart_says_so() {
    let _g = digikit();
    add("modules/a.dkm", OK | LOADED, 20, 0, 0);
    select("modules/a.dkm");
    unsafe { fk_boot_held(0) };
    open_modules();
    choose("A", "INFO");
    let r = info_rows();
    assert!(r.contains(&"STATUS RESTART NEEDED".to_string()), "{r:?}");
}

#[test]
fn info_says_unknown_when_the_fit_rule_did_not_count_every_module() {
    let _g = digikit();
    store_of_three();
    add("modules/unread.dkm", COMPAT, 10, 0, 0);
    select("modules/gone.dkm"); // saved, and the list has no row for it
    let fits = |name: &str| {
        choose(name, "INFO");
        let r = info_rows();
        tap_key(keys::NO); // back to the list
        r.into_iter().find(|r| r.starts_with("FITS")).unwrap()
    };
    // a complete list: the file is gone, and takes nothing
    open_modules();
    assert_eq!(fits("TOOL"), "FITS YES");
    assert_eq!(fits("UNREAD"), "FITS UNKNOWN");
    yes_on("UNREAD");
    assert_eq!(fits("TOOL"), "FITS UNKNOWN");
    leave();
    answer_confirm(false);
    unsafe { fk_full(1) };
    open_modules();
    assert_eq!(fits("TOOL"), "FITS UNKNOWN");
    assert_eq!(fits("HUGE"), "FITS NO: CPU 900K > 512K FREE");
}

#[test]
fn an_effects_unload_is_one_change() {
    let _g = digikit();
    store_of_three();
    loaded("modules/gain-fx.dkm", "test/gain-fx");
    select("modules/gain-fx.dkm");
    open_modules();
    // UNLOAD is the only change: no route is counted, nothing is written, no restart
    yes_on("GAIN-FX");
    leave();
    let (_, title, text, _) = dialog().unwrap();
    assert_eq!(
        (title.as_str(), text.as_str()),
        ("APPLY 1 CHANGE?", "NO RESTART")
    );
    answer_confirm(true);
    assert_eq!(unsafe { fk_puts() }, 0);
    assert_eq!(unsafe { fk_flushes() }, 0);
    assert_eq!(unsafe { fk_restarts() }, 0);
}

#[test]
fn no_without_changes_just_closes() {
    let _g = digikit();
    store_of_three();
    select("modules/tool.dkm");
    open_modules();
    leave();
    assert!(!view_open());
    assert_eq!(top_view(), "digikit");
    assert!(dialog().is_none());
    // a mark that was set and unset again is no change
    open_modules();
    yes_on("GAIN-FX");
    yes_on("GAIN-FX");
    leave();
    assert!(!view_open());
    assert!(dialog().is_none());
}

#[test]
fn no_to_the_question_drops_the_changes_and_closes() {
    let _g = digikit();
    store_of_three();
    open_modules();
    yes_on("TOOL");
    leave();
    answer_confirm(false);
    assert!(!view_open());
    assert_eq!(unsafe { fk_selection_sets() }, 0);
    open_modules();
    assert_eq!(unsafe { fk_tick(0) }, 0);
}

#[test]
fn no_with_changes_asks_to_apply_and_runs_it_live() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    add("modules/gain-fx.dkm", OK | LOADED, 100, 1, 0);
    add("modules/huge.dkm", OK, 900, 0, 1);
    select("modules/tool.dkm");
    open_modules();
    yes_on("TOOL"); // unchecks the saved one
    yes_on("GAIN-FX"); // unloads at restart, checked again
    leave();
    // the view stays and the question is asked
    assert!(view_open());
    let (kind, title, text, _) = dialog().unwrap();
    assert_eq!(
        (kind, title.as_str(), text.as_str()),
        (DialogKind::Confirm, "APPLY 2 CHANGES?", "NO RESTART")
    );
    answer_confirm(true);
    assert_eq!(unsafe { fk_selection_sets() }, 1);
    assert_eq!(unsafe { fk_set_count() }, 1);
    assert_eq!(cstr(unsafe { fk_set_path(0) }), "modules/gain-fx.dkm");
    // gain-fx is loaded already: the only job is the unload of tool, and the device does not restart
    poll_until_idle();
    assert_eq!(unsafe { fk_live_calls() }, 1);
    assert_eq!(live_call(0), (LIVE_UNLOAD, "modules/tool.dkm".to_string()));
    assert_eq!(unsafe { fk_restarts() }, 0);
}

#[test]
fn a_run_unloads_first_then_loads_and_the_module_reads_what_happens() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    add("modules/a.dkm", OK, 20, 0, 0);
    add("modules/b.dkm", OK, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_live_waits(1) };
    open_modules();
    yes_on("B"); // the loads are checked before the unload: the run still unloads first
    yes_on("A");
    yes_on("TOOL");
    leave();
    assert_eq!(dialog().unwrap().1, "APPLY 3 CHANGES?");
    answer_confirm(true);
    assert_eq!(unsafe { fk_restarts() }, 0);
    assert_eq!(unsafe { fk_poll_on() }, 1);
    unsafe { fk_poll() }; // the unload of tool is queued
    assert_eq!(row_of("TOOL"), "  TOOL|UNLOADING|UNLOADING");
    // the list is read-only until the run ends: its keys are held and change nothing, the transport goes on
    for key in [
        keys::YES,
        keys::NO,
        keys::UP,
        keys::DOWN,
        keys::LEFT,
        keys::RIGHT,
    ] {
        assert!(tap_key(key), "key {key} is held");
    }
    assert!(!tap_key(keys::PLAY), "PLAY passes");
    assert_eq!((unsafe { fk_tick(0) }, view_open()), (0, true));
    assert!(panel_words().is_empty(), "no panel during a run");
    assert!(dialog().is_none());
    unsafe { fk_poll() }; // still running
    unsafe { fk_poll() }; // finished: the store is scanned again, the next job follows
    assert_eq!(row_of("TOOL"), "  TOOL||TOOL");
    unsafe { fk_poll() };
    assert_eq!(row_of("A"), "* A|LOADING|LOADING");
    poll_until_idle();
    assert_eq!(unsafe { fk_live_calls() }, 3);
    // one apply is one change: every job but the last says that more follow
    assert_eq!(
        live_call(0),
        (LIVE_UNLOAD | LIVE_MORE, "modules/tool.dkm".to_string())
    );
    assert_eq!(
        live_call(1),
        (LIVE_LOAD | LIVE_MORE, "modules/a.dkm".to_string())
    );
    assert_eq!(live_call(2), (LIVE_LOAD, "modules/b.dkm".to_string()));
    // the run ended: the view is closed, and a new one shows what is loaded now
    assert!(!view_open());
    open_modules();
    assert_eq!(
        view_rows(),
        ["* A|LOADED|TOOL", "* B|LOADED|TOOL", "  TOOL||TOOL"]
    );
    assert_eq!(unsafe { fk_restarts() }, 0);
}

#[test]
fn a_view_closed_during_a_run_loses_neither_the_run_nor_its_last_dialog() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    add("modules/a.dkm", OK, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe {
        fk_live_waits(3);
        fk_live_script(1, 0, -83);
    }
    open_modules();
    yes_on("TOOL");
    yes_on("A");
    leave();
    answer_confirm(true);
    unsafe { fk_poll() };
    unsafe { bf_system_close() }; // a page key
    assert!(!view_open());
    // opened again while the run goes on: the running job reads so and the list is read-only
    open_modules();
    assert_eq!(row_of("TOOL"), "  TOOL|UNLOADING|UNLOADING");
    assert!(tap_key(keys::NO));
    assert!(view_open() && dialog().is_none());
    unsafe { bf_system_close() };
    poll_until_idle();
    assert_eq!(unsafe { fk_live_calls() }, 2);
    assert_eq!(dialog().unwrap().1, "A NOT APPLIED");
}

#[test]
fn a_run_ends_without_closing_a_view_it_did_not_start_in() {
    let _g = digikit();
    add("modules/a.dkm", OK, 20, 0, 0);
    unsafe { fk_live_waits(3) };
    open_modules();
    yes_on("A");
    leave();
    answer_confirm(true);
    unsafe { fk_poll() };
    unsafe { bf_system_close() }; // a page key
    open_modules();
    poll_until_idle();
    assert!(view_open(), "the reopened view stays");
    assert_eq!(view_rows(), ["* A|LOADED|TOOL"]);
}

/// One job of the run (the unload of tool, then a load) is refused or fails with `code`; the dialogs that follow.
fn refused_batch(queue_result: c_int, job_result: c_int) {
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    add("modules/a.dkm", OK, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_live_script(0, queue_result, job_result) };
    open_modules();
    yes_on("TOOL");
    yes_on("A");
    leave();
    answer_confirm(true);
    poll_until_idle();
    // the run ends at the first job that did not work: the load of a is not tried
    assert_eq!(unsafe { fk_live_calls() }, 1);
}

#[test]
fn a_refused_job_shows_not_applied_and_offers_the_restart() {
    let _g = digikit();
    refused_batch(0, -83);
    let (kind, title, text, _) = dialog().unwrap();
    assert_eq!(
        (kind, title.as_str(), text.as_str()),
        (DialogKind::Confirm, "TOOL NOT APPLIED", "STOP PLAYBACK")
    );
    answer_confirm(true);
    let (_, title, text, _) = dialog().expect("the restart question");
    assert_eq!(
        (title.as_str(), text.as_str()),
        ("RESTART TO APPLY?", "THE CHANGE IS SAVED")
    );
    assert_eq!(unsafe { fk_restarts() }, 0);
    answer_confirm(true);
    assert_eq!(unsafe { fk_restarts() }, 1);
}

#[test]
fn a_missing_service_is_not_applied_and_no_to_the_restart_leaves_the_device_running() {
    let _g = digikit();
    refused_batch(-73, 0); // E_MISSING at the queue
    let (_, dtitle, text, _) = dialog().unwrap();
    assert_eq!(
        (dtitle.as_str(), text.as_str()),
        ("TOOL NOT APPLIED", "NO SERVICE")
    );
    answer_confirm(false);
    assert_eq!(dialog().unwrap().1, "RESTART TO APPLY?");
    answer_confirm(false);
    assert!(dialog().is_none());
    assert_eq!(unsafe { fk_restarts() }, 0);
    // the selection is saved; the list is back to the scan of what is loaded
    assert_eq!(unsafe { fk_selection_sets() }, 1);
    assert!(view_open());
}

#[test]
fn the_text_of_each_live_refusal() {
    for (code, text) in [
        (-84, "HAS MENUS"),
        (-85, "ON AN FX ROUTE"),
        (-86, "KEYS CHANGED"),
        (-87, "RESTART NEEDED"),
        (-53, "UPLOAD OPEN"),
    ] {
        let _g = digikit();
        refused_batch(0, code);
        assert_eq!(dialog().unwrap().2, text, "code {code}");
    }
}

#[test]
fn leaving_safe_mode_restarts_directly() {
    let _g = digikit();
    add("modules/tool.dkm", OK, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_boot_safe() };
    open_digikit();
    dismiss_message(); // the safe-mode notice
    pick_root(MODULES + 1); // the SAFE row comes first
    leave();
    let (_, title, text, _) = dialog().unwrap();
    assert_eq!(
        (title.as_str(), text.as_str()),
        ("APPLY & RESTART?", "LEAVES SAFE MODE")
    );
    answer_confirm(true);
    assert_eq!(
        (unsafe { fk_restarts() }, unsafe { fk_live_calls() }),
        (1, 0)
    );
}

/// NO at MODULES in safe mode with a card `broken` that cannot be read, then YES on the question: the device restarts and the saved selection is not written.
fn leave_safe_mode_over_an_unread_card(broken: impl Fn()) {
    let _g = digikit();
    add("modules/tool.dkm", OK, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_boot_safe() };
    broken();
    open_digikit();
    dismiss_message(); // the safe-mode notice
    pick_root(MODULES + 1);
    leave();
    assert_eq!(dialog().unwrap().2, "LEAVES SAFE MODE");
    answer_confirm(true);
    assert_eq!(
        (unsafe { fk_restarts() }, unsafe { fk_selection_sets() }),
        (1, 0)
    );
}

#[test]
fn leaving_safe_mode_after_a_failed_scan_keeps_the_saved_selection() {
    leave_safe_mode_over_an_unread_card(|| unsafe { fk_scan_result(-3) });
}

#[test]
fn leaving_safe_mode_with_an_unreadable_selection_keeps_it() {
    leave_safe_mode_over_an_unread_card(|| unsafe { fk_selection_get_result(-3) });
}

#[test]
fn boot_results_follow_the_boot_selection_after_a_live_save() {
    let _g = digikit();
    add("modules/x.dkm", OK | LOADED, 20, 0, 0);
    add("modules/a.dkm", OK, 20, 0, 0);
    select("modules/x.dkm");
    select("modules/a.dkm");
    // the boot loaded x and a failed at selection index 1 for a missing module
    let n = CString::new("usb-bulk").unwrap();
    unsafe { fk_boot_needs(1, n.as_ptr()) };
    open_modules();
    yes_on("X"); // unload x: the saved selection is [a] from now on, a has index 0 there and 1 at the boot
    leave();
    answer_confirm(true);
    poll_until_idle();
    open_modules();
    choose("A", "INFO");
    assert!(
        info_rows().contains(&"NEEDS USB-BULK".to_string()),
        "{:?}",
        info_rows()
    );
}

#[test]
fn the_settings_menu_is_built_once_per_module_whatever_the_applies_do_to_the_module_order() {
    let _g = digikit();
    add("modules/a.dkm", OK | LOADED, 20, 0, 0);
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    add("modules/b.dkm", OK, 20, 0, 0);
    loaded("modules/a.dkm", "test/a"); // before tool in the runtime's list
    loaded_menu("modules/tool.dkm", "digikit/tool");
    select("modules/a.dkm");
    select("modules/tool.dkm");
    open_modules();
    let open_settings = || {
        choose("TOOL", "SETTINGS...");
        let h = unsafe { fk_set_handle(0) };
        assert_eq!(render(), ["HELD 0", "RELEASE"]);
        press_no();
        h
    };
    let first = open_settings();
    assert_ne!(first, 0);
    // two applies: a is unloaded (tool moves to index 0 of the runtime's list), then b is loaded and a again
    yes_on("A");
    leave();
    answer_confirm(true);
    poll_until_idle();
    open_modules();
    yes_on("B");
    yes_on("A");
    leave();
    answer_confirm(true);
    poll_until_idle();
    open_modules();
    assert_eq!(
        open_settings(),
        first,
        "the menu of the module is built once"
    );
    assert_eq!(
        unsafe { fk_settings_runs() },
        2,
        "its rows are filled at each open"
    );
}

#[test]
fn about_names_the_boot_modules_that_have_no_file() {
    let _g = digikit();
    add("modules/a.dkm", OK | LOADED, 20, 0, 0);
    select("modules/a.dkm");
    unsafe { fk_boot_count(1) };
    let rows = about();
    assert!(!rows.iter().any(|s| s.starts_with("A.DKM")), "{rows:?}");
    // two boot names with no file in the store: MODULES cannot list them
    let (c, d) = (
        CString::new("c.dkm").unwrap(),
        CString::new("d.dkm").unwrap(),
    );
    unsafe {
        fk_boot_rename(0, c.as_ptr());
        fk_boot_rename(1, d.as_ptr());
        fk_boot_count(2);
    }
    let rows = about();
    assert!(
        rows.iter().any(|s| s.starts_with("C.DKM - "))
            && rows.iter().any(|s| s.starts_with("D.DKM - ")),
        "{rows:?}"
    );
}

#[test]
fn a_failed_unload_and_a_failed_load_leave_their_words_in_the_list() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    add("modules/a.dkm", OK, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_live_script(0, 0, -83) };
    open_modules();
    yes_on("TOOL");
    yes_on("A");
    leave();
    answer_confirm(true);
    poll_until_idle();
    answer_confirm(false); // NOT APPLIED
    answer_confirm(false); // RESTART TO APPLY?: no
                           // the unload did not happen: tool is loaded and not selected; the load was not tried: a is selected and not loaded
    assert_eq!(row_of("TOOL"), "  TOOL|UNLOADS AT RESTART|TOOL");
    assert_eq!(row_of("A"), "  A|NOT LOADED|TOOL");
}

#[test]
fn a_refused_restart_leaving_safe_mode_shows_the_reason() {
    let _g = digikit();
    add("modules/tool.dkm", OK, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_boot_safe() };
    unsafe { fk_restart_result(-43) };
    open_digikit();
    dismiss_message(); // the safe-mode notice
    pick_root(MODULES + 1);
    leave();
    answer_confirm(true);
    assert_eq!(dialog().unwrap().2, "CARD BUSY");
}

#[test]
fn a_dialog_that_finds_another_open_waits_for_the_next_pass() {
    let _g = digikit();
    open_digikit();
    unsafe { fk_say_twice() };
    assert_eq!(dialog().unwrap().1, "FIRST");
    answer_confirm(false);
    assert!(dialog().is_none());
    unsafe { fk_say_poll() };
    assert_eq!(dialog().unwrap().1, "SECOND");
}

#[test]
fn a_busy_job_slot_reads_waiting() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_live_script(0, -12, 0) }; // E_BUSY at the queue
    open_modules();
    yes_on("TOOL");
    leave();
    answer_confirm(true);
    unsafe { fk_poll() };
    assert_eq!(row_of("TOOL"), "  TOOL|WAITING|WAITING");
}

#[test]
fn a_queue_that_cannot_be_polled_shows_the_status_and_offers_the_restart() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    select("modules/tool.dkm");
    unsafe { fk_poll_slots(0) };
    open_modules();
    yes_on("TOOL");
    leave();
    answer_confirm(true);
    let (_, title, text, _) = dialog().unwrap();
    assert_eq!(
        (title.as_str(), text.as_str()),
        ("NOT APPLIED", "NO MEMORY")
    );
    answer_confirm(false);
    assert_eq!(dialog().unwrap().1, "RESTART TO APPLY?");
}

#[test]
fn a_settings_page_holds_no_module_rows_once_it_is_left() {
    let _g = digikit();
    store_of_three();
    loaded_menu("modules/tool.dkm", "digikit/tool");
    select("modules/tool.dkm");
    open_modules();
    choose("TOOL", "SETTINGS...");
    assert_eq!(render(), ["HELD 0", "RELEASE"]);
    assert_eq!(
        (unsafe { fk_settings_runs() }, unsafe { fk_set_open(0) }),
        (1, 1)
    );
    // while the page is open nothing is released
    unsafe { fk_settings_poll() };
    assert_eq!(unsafe { fk_set_open(0) }, 1);
    press_no(); // the page is left
    unsafe { fk_settings_poll() };
    // released: the page was filled again without the module (the module's menu function did not run) and nothing keeps it open
    assert_eq!(
        (unsafe { fk_settings_runs() }, unsafe { fk_set_open(0) }),
        (1, 0)
    );
    assert_eq!(unsafe { fk_poll_on() }, 0);
    // opened again, the page works as before
    choose("TOOL", "SETTINGS...");
    assert_eq!(render(), ["HELD 0", "RELEASE"]);
    assert_eq!(unsafe { fk_settings_runs() }, 2);
    press_yes(1);
    assert_eq!(unsafe { fk_settings_acts() }, 1);
}

/// While a module's SETTINGS page is open the page holds the module with the runtime (`dkrt_menu_built`: its rows point into the module's code, so a live unload or reload is
/// refused with `E_RELOAD_MENUS`); leaving the page gives the hold back (`dkrt_menu_release`), once, and opening it again holds again.
#[test]
fn an_open_settings_page_holds_its_module_and_leaving_it_gives_the_hold_back() {
    let _g = digikit();
    store_of_three();
    loaded_menu("modules/tool.dkm", "digikit/tool");
    select("modules/tool.dkm");
    open_modules();
    assert_eq!(unsafe { fk_menu_held() }, 0, "no page open: no hold");
    choose("TOOL", "SETTINGS...");
    assert_eq!(render(), ["HELD 0", "RELEASE"]);
    assert_eq!(
        unsafe { fk_menu_held() },
        1,
        "the open page holds the module"
    );
    unsafe { fk_settings_poll() };
    assert_eq!(
        unsafe { fk_menu_held() },
        1,
        "polling an open page keeps the hold and takes no second one"
    );
    press_no(); // the page is left
    unsafe { fk_settings_poll() };
    assert_eq!(
        unsafe { fk_menu_held() },
        0,
        "the left page gave the hold back"
    );
    unsafe { fk_settings_poll() };
    assert_eq!(unsafe { fk_menu_held() }, 0, "once");
    choose("TOOL", "SETTINGS...");
    assert_eq!(unsafe { fk_menu_held() }, 1, "opened again: held again");
}

/// A live apply releases an open page before its jobs (`applying_releases_an_open_settings_page_before_the_jobs`): the hold goes with the page.
#[test]
fn the_release_before_an_apply_gives_the_hold_back_too() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    loaded_menu("modules/tool.dkm", "digikit/tool");
    select("modules/tool.dkm");
    open_modules();
    choose("TOOL", "SETTINGS...");
    press_no();
    assert_eq!(
        unsafe { fk_menu_held() },
        1,
        "the page is left but not released yet"
    );
    yes_on("TOOL");
    leave();
    answer_confirm(true);
    assert_eq!(
        unsafe { fk_menu_held() },
        0,
        "the batch that unloads the module finds no hold"
    );
    poll_until_idle();
}

#[test]
fn a_settings_page_of_a_module_that_is_gone_shows_not_loaded_and_calls_nothing() {
    let _g = digikit();
    store_of_three();
    loaded_menu("modules/tool.dkm", "digikit/tool");
    select("modules/tool.dkm");
    open_modules();
    choose("TOOL", "SETTINGS...");
    assert_eq!(unsafe { fk_settings_runs() }, 1);
    // the module goes away while its page is filled again
    let path = CString::new("modules/tool.dkm").unwrap();
    unsafe { fk_unload_module(path.as_ptr()) };
    unsafe { fk_set_refresh(0) };
    assert_eq!(render(), ["MODULE NOT LOADED"]);
    assert_eq!(
        unsafe { fk_settings_runs() },
        1,
        "no call reached the old module"
    );
    // loaded again: the page works
    loaded_menu("modules/tool.dkm", "digikit/tool");
    unsafe { fk_set_refresh(0) };
    assert_eq!(render(), ["HELD 0", "RELEASE"]);
    assert_eq!(unsafe { fk_settings_runs() }, 2);
}

#[test]
fn applying_releases_an_open_settings_page_before_the_jobs() {
    let _g = digikit();
    add("modules/tool.dkm", OK | LOADED, 20, 0, 0);
    loaded_menu("modules/tool.dkm", "digikit/tool");
    select("modules/tool.dkm");
    open_modules();
    choose("TOOL", "SETTINGS...");
    press_no(); // back to the list; the page is left but not released yet
    assert_eq!(unsafe { fk_set_open(0) }, 1);
    yes_on("TOOL");
    leave();
    answer_confirm(true);
    assert_eq!(
        unsafe { fk_set_open(0) },
        0,
        "no page keeps rows of the module the batch unloads"
    );
    poll_until_idle();
}

/// The BOOT line of ABOUT and the missing module on INFO: a selected module that the boot could not load for a missing module (moved from the device test of a module that needs a missing core
/// module).
#[test]
fn a_failed_boot_load_counts_on_about_and_names_the_missing_module_on_info() {
    let _g = digikit();
    add("modules/usb-fast.dkm", OK, 20, 0, 0);
    select("modules/usb-fast.dkm");
    let n = CString::new("usb-bulk").unwrap();
    unsafe { fk_boot_needs(0, n.as_ptr()) };
    let rows = about();
    assert!(rows.iter().any(|r| r.starts_with("0 OF 1")), "{rows:?}");
    open_modules();
    choose("USB-FAST", "INFO");
    let info = info_rows();
    assert!(info.contains(&"NEEDS USB-BULK".to_string()), "{info:?}");
    assert!(!info.iter().any(|r| r.starts_with("RESULT")), "{info:?}");
}

/// The keys the top view takes, each on a screen opened anew. A key it does not take goes to the pool's key default (dkrt-ui-views, `key_default.rs`, tested there): a plain TRIG stops, PLAY, STOP, TRK,
/// FUNC and TEMPO go on to the firmware (TRK + TRIG is the TRK overlay's above the page).
fn keys_taken(open: impl Fn()) -> Vec<u32> {
    (1..=dkrt_sdk::keys::LEVEL_PUSH)
        .filter(|&key| {
            unsafe { fk_reset() };
            open();
            tap_key(key)
        })
        .collect()
}

#[test]
fn every_screen_takes_its_own_keys_and_leaves_the_rest() {
    use dkrt_sdk::keys as k;
    let _g = session();
    let list: Vec<u32> = [k::YES, k::UP, k::NO, k::LEFT, k::DOWN, k::RIGHT]
        .into_iter()
        .chain(k::ENC1..=k::LEVEL_PUSH)
        .collect();
    let scroll = vec![k::UP, k::NO, k::DOWN];
    let card = || {
        store_of_three();
        open_modules();
    };
    assert_eq!(keys_taken(card), list, "the list");
    for side in [keys::LEFT, keys::RIGHT] {
        let panel = || {
            card();
            tap_key(side);
        };
        assert_eq!(keys_taken(panel), list, "a side panel");
    }
    let info = || {
        store_of_three();
        open_modules();
        choose("TOOL", "INFO");
        assert!(!info_rows().is_empty());
    };
    assert_eq!(keys_taken(info), list, "INFO is modal over the list");
    assert_eq!(keys_taken(open_digikit), list, "the root, a stock list");
    for row in 0..MODULES {
        let page = || {
            open_digikit();
            pick_root(row);
        };
        assert_eq!(keys_taken(page), scroll, "ABOUT, HEALTH and MEMORY");
    }
    let applying = || {
        store_of_three();
        unsafe { fk_live_waits(1) };
        open_modules();
        yes_on("TOOL");
        leave();
        answer_confirm(true);
        unsafe { fk_poll() };
        assert_eq!(row_of("TOOL"), "* TOOL|LOADING|LOADING");
    };
    assert_eq!(
        keys_taken(applying),
        list,
        "an apply holds the list's keys only"
    );
}

/// Only a list that came back full, or that a read error or a busy store ended, may leave a module out: it says so, and ABOUT names no boot module as missing.
#[test]
fn each_store_state_says_whether_the_list_may_leave_modules_out() {
    for (state, scan, full, partial) in [
        ("good", 0, 0, false),
        ("full", 0, 1, true),
        ("read error", -3, 0, true),
        ("busy", E_BUSY, 0, true),
        ("no store", -1, 0, false),
        ("bad store", -2, 0, false),
    ] {
        let _g = digikit();
        add("modules/a.dkm", OK, 20, 0, 0);
        let gone = CString::new("gone.dkm").unwrap();
        unsafe {
            fk_boot_rename(0, gone.as_ptr());
            fk_boot_count(1);
            fk_scan_result(scan);
            fk_full(full);
        }
        open_modules();
        assert_eq!(drew("MAY NOT SHOW ALL"), partial, "{state}");
        leave();
        let rows = about();
        let named = rows.iter().any(|s| s.starts_with("GONE.DKM"));
        assert_eq!(named, !partial, "{state}: {rows:?}");
    }
}
