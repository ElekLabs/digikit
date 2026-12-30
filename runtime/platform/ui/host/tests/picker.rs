//! The sample picker (sdk/src/sample/picker.c) on the fake <dk/platform/ui.h> and fakes of the listing and pool imports: the SMP pool list, the browser, the INFO page, keys
//! and texts. The pure functions of the system package (row_sort.c, sample_text.c, text.c, path.c of runtime/apps/ui-components) have their own tests at the end.
use dkui_host::driver::{advance_ms, dialog, dismiss_message, tick_periods};
use dkui_host::*;
use std::ffi::{c_char, c_int, CStr, CString};

extern "C" {
    fn ps_depth() -> c_int;
    fn ps_refuse_open(refuse: c_int);
    fn ps_cursor() -> u32;
    fn ps_title() -> *const c_char;
    fn ps_count() -> u32;
    fn ps_row(i: u32, out: *mut c_char, cap: u32);
    fn ps_drawn(text: *const c_char) -> c_int;
    fn ps_press_yes(row: u32);
    fn ps_press_right(row: u32);
    fn ps_choose_panel_row(item: u32);
    fn ps_press_no();
    fn ps_defer_close(on: c_int);
    fn ps_gone();
    fn pf_reset();
    fn pf_init(handle: u32) -> c_int;
    fn pf_open_pool(current: c_int, with_pick: c_int);
    fn pf_fini();
    fn pf_arena_full(on: c_int);
    fn pf_arena_blocks() -> c_int;
    fn pf_init_with(pool: c_int, files: c_int, ui: c_int) -> c_int;
    fn pf_init_stored() -> c_int;
    fn pf_store(key: *const c_char, value: *const c_char);
    fn pf_stored(key: *const c_char) -> *const c_char;
    fn pf_put_result(rc: c_int);
    fn pf_removes() -> c_int;
    fn pf_add(path: *const c_char, dir: c_int, size: u32);
    fn pf_finish();
    fn pf_partial();
    fn pf_stale_notify();
    fn pf_fail(rc: c_int);
    fn pf_list_result(rc: c_int);
    fn pf_list_calls() -> c_int;
    fn pf_cancels() -> c_int;
    fn pf_list_dir() -> *const c_char;
    fn pf_track(t: c_int, status: c_int, path: *const c_char, frames: u32, rate: u32, ch: u32);
    fn pf_status(t: c_int, status: c_int);
    fn pf_set_result(rc: c_int);
    fn pf_sets() -> c_int;
    fn pf_clears() -> c_int;
    fn pf_last_index() -> c_int;
    fn pf_picks() -> c_int;
    fn pf_last_pick() -> c_int;
    fn pf_last_path() -> *const c_char;
    fn cf_init() -> c_int;
    fn cf_open(current: c_int, with_text: c_int) -> c_int;
    fn cf_open_without_fill() -> c_int;
    fn cf_fill_result(rc: c_int);
    fn cf_done_calls() -> c_int;
    fn cf_last_done() -> c_int;
    fn cf_fill_calls() -> c_int;
    fn cf_last_slot() -> c_int;
    fn cf_last_fill() -> *const c_char;
    fn cf_panel_entry() -> c_int;
    fn cf_local_labels();
    fn cf_panel_ran() -> c_int;

    fn dk_chooser_browse(slot: c_int);
    fn dk_text_trunc(out: *mut c_char, name: *const c_char, max: u32);
    fn dk_text_size(out: *mut c_char, bytes: u32);
    fn dk_text_secs(out: *mut c_char, frames: u32, rate: u32);
    fn dk_path_join(out: *mut c_char, cap: u32, dir: *const c_char, leaf: *const c_char) -> u32;
    fn dk_path_parent(dir: *mut c_char) -> c_int;
    fn dk_path_split(
        path: *const c_char,
        dir: *mut c_char,
        dir_cap: u32,
        leaf: *mut c_char,
        leaf_cap: u32,
    ) -> c_int;
    fn dk_sample_slot_err_info(out: *mut c_char, code: c_int);
    fn dk_sample_slot_cell(out: *mut Cell, index: i32, current: i32, state: *const SlotState);
}

/// `dk_chooser_cell` and `dk_sample_slot_state` of <dk/chooser/logic.h>.
#[repr(C)]
struct Cell {
    left: [c_char; 4],
    name: [c_char; 48],
    right: [c_char; 16],
}
const _: () = assert!(
    std::mem::size_of::<Cell>() == 68,
    "dk_chooser_cell is frozen"
);
#[repr(C)]
struct SlotState {
    size: u32,
    status: i32,
    name: *const c_char,
    frames: u32,
    rate: u32,
    channels: u32,
}

/// The cell of pool entry `index` in a state, as (left, name, right).
fn cell_of(
    index: i32,
    current: bool,
    status: i32,
    name: &str,
    frames: u32,
    rate: u32,
    channels: u32,
) -> (String, String, String) {
    let name = c(name);
    let state = SlotState {
        size: std::mem::size_of::<SlotState>() as u32,
        status,
        name: name.as_ptr(),
        frames,
        rate,
        channels,
    };
    let mut out = Cell {
        left: [0; 4],
        name: [0; 48],
        right: [0; 16],
    };
    unsafe { dk_sample_slot_cell(&mut out, index, current as i32, &state) };
    let text = |p: &[c_char]| {
        unsafe { CStr::from_ptr(p.as_ptr()) }
            .to_str()
            .unwrap()
            .to_string()
    };
    (text(&out.left), text(&out.name), text(&out.right))
}

const E_NOT_FOUND: i32 = -1;
const E_READ: i32 = -3;
const E_FORMAT: i32 = -5;
const E_TOO_BIG: i32 = -13;
const E_LOST: i32 = -15;
const E_POOL: i32 = -16;
const E_CHANGED: i32 = -17;
const E_SEL_PATH: i32 = -40;
const E_CONTRACT: i32 = -48;
const E_PEER_NOT_READY: i32 = -95;
const QUEUED: i32 = 1;
const LOADING: i32 = 2;
const READY: i32 = 3;

// The picker runs over the real chooser screen and view (tests/c/chooser_driver.c): these are the old driver's names over it.
fn depth() -> usize {
    unsafe { ps_depth() as usize }
}
fn cursor() -> usize {
    unsafe { ps_cursor() as usize }
}
fn title() -> String {
    unsafe { CStr::from_ptr(ps_title()) }
        .to_string_lossy()
        .into_owned()
}
/// What is on screen: the INFO lines, the open panel's rows, or the rows of the list as "left name right".
fn render() -> Vec<String> {
    let n = unsafe { ps_count() };
    if n == 0 {
        // no rows: the text the list shows centred, if the flow gave one
        let mut buf = [0 as c_char; 400];
        unsafe { ps_row(0, buf.as_mut_ptr(), buf.len() as u32) };
        let text = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        return if text.is_empty() {
            vec![]
        } else {
            vec![text.into_owned()]
        };
    }
    (0..n)
        .map(|i| {
            let mut buf = [0 as c_char; 400];
            unsafe { ps_row(i, buf.as_mut_ptr(), buf.len() as u32) };
            unsafe { CStr::from_ptr(buf.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}
fn drawn(text: &str) -> bool {
    unsafe { ps_drawn(c(text).as_ptr()) == 1 }
}
fn press_yes(row: usize) {
    unsafe { ps_press_yes(row as u32) }
}
fn press_right(row: usize) {
    unsafe { ps_press_right(row as u32) }
}
fn choose_panel_row(item: usize) {
    unsafe { ps_choose_panel_row(item as u32) }
}
fn press_no() {
    unsafe { ps_press_no() }
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}
fn add(path: &str, dir: bool, size: u32) {
    unsafe { pf_add(c(path).as_ptr(), dir as c_int, size) }
}
fn track(t: i32, status: i32, path: &str, frames: u32, rate: u32, ch: u32) {
    unsafe { pf_track(t, status, c(path).as_ptr(), frames, rate, ch) }
}
fn last_path() -> String {
    unsafe { CStr::from_ptr(pf_last_path()) }
        .to_string_lossy()
        .into_owned()
}
fn list_dir() -> String {
    unsafe { CStr::from_ptr(pf_list_dir()) }
        .to_string_lossy()
        .into_owned()
}
/// The rows of the list as render() shows them.
fn rows() -> Vec<String> {
    render()
}
/// The row of pool slot `i` in the list.
fn entry(i: usize) -> String {
    rows()[i].clone()
}

/// A session with the picker started and the pool list open (what a click on SMP does), the SMP value at `current`.
fn start_at(current: i32) -> std::sync::MutexGuard<'static, ()> {
    let g = session();
    unsafe {
        pf_reset();
        assert_eq!(pf_init(1), 0);
        pf_open_pool(current, 1);
    }
    assert_eq!(depth(), 1);
    g
}
fn start() -> std::sync::MutexGuard<'static, ()> {
    start_at(0)
}

/// YES on slot 0: the browser opens and lists `entries` (path, is_dir, size) to the end.
fn browse(entries: &[(&str, bool, u32)]) {
    browse_slot(0, entries);
}
/// YES on slot `slot`: the browser opens for it and lists `entries` to the end.
fn browse_slot(slot: usize, entries: &[(&str, bool, u32)]) {
    press_yes(slot);
    for (p, d, s) in entries {
        add(p, *d, *s);
    }
    unsafe { pf_finish() };
}

/// RIGHT on slot `slot` and REPLACE (the first panel row): the browser opens for it and lists `entries` to the end.
fn replace_slot(slot: usize, entries: &[(&str, bool, u32)]) {
    press_right(slot);
    choose_panel_row(0);
    for (p, d, s) in entries {
        add(p, *d, *s);
    }
    unsafe { pf_finish() };
}

/// The open dialog is the stock Message window with these two lines (an error of the flow); the user closes it.
fn assert_message(line1: &str, line2: &str) {
    let (kind, a, b, _) = dialog().expect("a message is open");
    assert_eq!(
        (kind, a.as_str(), b.as_str()),
        (DialogKind::Message, line1, line2)
    );
    dismiss_message();
}

#[test]
fn nothing_opens_without_a_handle_a_client_or_lists() {
    let _g = session();
    unsafe {
        pf_reset();
        assert_eq!(pf_init(0), -73, "no pool handle");
        pf_open_pool(0, 1);
    }
    assert_eq!(depth(), 0);
    unsafe {
        pf_reset();
        assert_eq!(pf_init(1), 0);
        ps_refuse_open(1);
        pf_open_pool(0, 1);
    }
    assert_eq!(depth(), 0, "the view pool refuses the view");
    assert_eq!(toasts(), vec!["SMP NOT SET"], "the click is not silent");
}

#[test]
fn a_missing_pool_listing_or_ui_handle_cannot_open_the_pool() {
    let _g = session();
    for (pool, files, ui) in [(0, 1, 1), (1, 0, 1), (1, 1, 0)] {
        unsafe {
            pf_reset();
            assert_eq!(pf_init_with(pool, files, ui), -73);
            pf_open_pool(0, 1);
        }
        assert_eq!(depth(), 0);
    }
}

#[test]
fn the_pool_list_is_sixteen_slots_numbered_like_the_knob() {
    let _g = session();
    unsafe {
        pf_reset();
        track(0, READY, "KICKS/KICK808", 57600, 48000, 2);
        track(1, READY, "SNARE_A", 19200, 48000, 1);
        track(2, LOADING, "LONG/PATH/LOOP", 0, 0, 0);
        track(3, QUEUED, "X", 0, 0, 0);
        track(4, E_POOL, "BIGONE", 0, 0, 0);
        pf_init(1);
        pf_open_pool(1, 1);
    }
    assert_eq!(title(), "SAMPLES");
    let r = rows();
    assert_eq!(r.len(), 16);
    assert_eq!(r[0], "00 KICK808 S 1.2s");
    assert_eq!(r[1], "01>SNARE_A M 0.4s", "the SMP value is marked");
    assert_eq!(r[2], "02 LOOP LOADING...");
    assert_eq!(r[3], "03 X QUEUED");
    assert_eq!(r[4], "04 BIGONE !POOL FULL");
    assert_eq!(r[5], "05 -");
    assert_eq!(r[15], "15 -");
    assert_eq!(cursor(), 1, "the cursor starts on the current slot");
    assert!(r.iter().all(|x| x.len() <= 23));
}

#[test]
fn the_error_tails_and_info_texts_of_every_code() {
    let cases = [
        (E_NOT_FOUND, "!MISSING", "FILE NOT FOUND"),
        (E_READ, "!READ ERROR", "CARD READ FAILED"),
        (E_FORMAT, "!BAD FORMAT", "NEEDS PCM16 48K WAV"),
        (E_TOO_BIG, "!TOO BIG", "DOES NOT FIT THE POOL"),
        (E_LOST, "!LOST", "LOST, RELOAD FAILED"),
        (E_POOL, "!POOL FULL", "POOL FULL: CLEAR ONE"),
        (E_CHANGED, "!CHANGED", "FILE HAS CHANGED"),
        (E_SEL_PATH, "!BAD PATH", "PATH TOO LONG OR BAD"),
        (E_CONTRACT, "NO SAMPLE POOL", "NO SAMPLE POOL"),
        (E_PEER_NOT_READY, "!NO PEER", "PEER NOT READY"),
        (-99, "!ERR -99", "ERR -99"),
    ];
    for (code, tail, info) in cases {
        let mut b = [0 as c_char; 32];
        unsafe { dk_sample_slot_err_info(b.as_mut_ptr(), code) };
        assert_eq!(
            unsafe { CStr::from_ptr(b.as_ptr()) }.to_str().unwrap(),
            info
        );
        assert!(tail.len() <= 14);
        // the cell reads the same table: the error tail in the right column, the name kept
        let (_, name, right) = cell_of(4, false, code, "LOOP", 0, 0, 0);
        assert_eq!((name.as_str(), right.as_str()), ("LOOP", tail));
    }
}

/// One case per state: the pool index, the SMP value, the state, and the cell the screen gets (left, name, right).
#[test]
fn the_cell_of_a_pool_entry_per_state() {
    #[rustfmt::skip]
    let cases = [
        // (index, current, status, name, frames, rate, ch) -> (left, name, right)
        ((0, false, 0, "", 0, 0, 0), ("00", "-", "")),
        ((15, true, 0, "", 0, 0, 0), ("15>", "-", "")),
        ((1, false, QUEUED, "X", 0, 0, 0), ("01", "X", "QUEUED")),
        ((2, false, LOADING, "LOOP", 0, 0, 0), ("02", "LOOP", "LOADING...")),
        ((3, true, LOADING, "LOOP", 0, 0, 0), ("03>", "LOOP", "LOADING...")),
        ((0, false, READY, "KICK808", 57600, 48000, 2), ("00", "KICK808", "S 1.2s")),
        ((1, true, READY, "SNARE_A", 19200, 48000, 1), ("01>", "SNARE_A", "M 0.4s")),
        ((4, false, E_POOL, "BIGONE", 0, 0, 0), ("04", "BIGONE", "!POOL FULL")),
        ((5, true, E_TOO_BIG, "HUGE", 0, 0, 0), ("05>", "HUGE", "!TOO BIG")),
        ((9, false, E_CONTRACT, "", 0, 0, 0), ("09", "", "NO SAMPLE POOL")),
    ];
    for ((index, current, status, name, frames, rate, ch), (left, nm, right)) in cases {
        let got = cell_of(index, current, status, name, frames, rate, ch);
        assert_eq!(
            got,
            (left.into(), nm.into(), right.into()),
            "entry {index} in status {status}"
        );
    }
}

#[test]
fn a_name_is_cut_to_the_cell_and_never_to_the_screen() {
    let long = "N".repeat(60);
    let (_, name, _) = cell_of(0, false, READY, &long, 100, 48000, 1);
    assert_eq!(name.len(), 47, "the cell holds 47 characters and a NUL");
    let (_, name, _) = cell_of(0, false, READY, "KICK_LONG_NAME_FINAL", 100, 48000, 2);
    assert_eq!(
        name, "KICK_LONG_NAME_FINAL",
        "the column layout cuts it, not the cell"
    );
}

#[test]
fn browser_lists_folders_first_sorted_without_case() {
    let _g = start();
    press_yes(0);
    assert_eq!(rows(), vec!["READING..."]);
    assert_eq!(list_dir(), "");
    add("zeta", false, 2048);
    add("Bass", true, 0);
    add("apple", false, 100 * 1024);
    add("alpha", true, 0);
    add("Beta", false, 1500 * 1024);
    unsafe { pf_finish() };
    assert_eq!(
        rows(),
        vec![
            ".. /",
            "> alpha",
            "> Bass",
            "apple 100K",
            "Beta 1.5M",
            "zeta 2K"
        ]
    );
}

#[test]
fn rows_stay_hidden_until_the_listing_ends() {
    let _g = start();
    press_yes(0);
    add("a", false, 1);
    unsafe { pf_partial() };
    assert_eq!(rows(), vec!["READING..."]);
    unsafe { pf_finish() };
    assert_eq!(rows().len(), 2);
    assert_eq!(rows()[1], "a 1K");
}

/// The flow's rows are stable only when read: while a listing runs the screen is told there are none, and draws none (a relist never shows the names of the folder before).
#[test]
fn no_row_is_drawn_while_a_listing_runs_and_no_old_name_shows_after_a_relist() {
    let _g = start();
    browse(&[("DRUMS", true, 0), ("A.WAV", false, 1)]);
    assert_eq!(rows().len(), 3);
    press_yes(1); // into DRUMS: the listing runs
    assert_eq!(unsafe { ps_count() }, 0, "no row while it reads");
    assert_eq!(rows(), vec!["READING..."]);
    assert!(drawn("READING..."), "the frame says it reads");
    assert!(
        !drawn("A.WAV") && !drawn("> DRUMS"),
        "no old name on the frame"
    );
    add("B.WAV", false, 2048);
    unsafe { pf_finish() };
    assert_eq!(
        rows(),
        vec![".. /DRUMS", "B.WAV 2K"],
        "only the new folder's rows"
    );
}

#[test]
fn a_long_name_keeps_its_start_and_end() {
    let _g = start();
    browse(&[
        ("KICK_LONG_NAME_THAT_ENDS_FINAL_MIX", false, 90 * 1024),
        ("FOLDER_WITH_A_VERY_LONG_NAME_HERE", true, 0),
    ]);
    let r = rows();
    // the cell keeps the whole name: the screen cuts it by the width of its column (the stories show it)
    assert_eq!(r[1], "> FOLDER_WITH_A_VERY_LONG_NAME_HERE");
    assert_eq!(r[2], "KICK_LONG_NAME_THAT_ENDS_FINAL_MIX 90K");
}

#[test]
fn the_cap_keeps_the_first_128_in_sort_order_and_counts_the_rest() {
    let _g = start();
    press_yes(0);
    // 200 files arriving in reverse order; a folder arrives last and still sorts first
    for i in (0..200).rev() {
        add(&format!("F{i:03}"), false, 1024);
    }
    add("DIR", true, 0);
    // the fake provider holds 400 rows
    unsafe { pf_finish() };
    let r = rows();
    assert_eq!(r.len(), 1 + 128 + 1);
    assert_eq!(r[1], "> DIR");
    assert_eq!(r[2], "F000 1K");
    assert_eq!(r[128], "F126 1K");
    assert_eq!(r[129], "+73 MORE");
}

#[test]
fn a_name_over_47_bytes_is_not_shown_and_counts_as_hidden() {
    let _g = start();
    browse(&[(&"N".repeat(48), false, 1024), ("ok", false, 1024)]);
    assert_eq!(rows(), vec![".. /", "ok 1K", "+1 MORE"]);
}

#[test]
fn an_empty_folder_and_a_failed_listing() {
    let _g = start();
    browse(&[]);
    assert_eq!(rows(), vec![".. /", "NO SAMPLES HERE"]);
    press_no();
    assert_eq!(depth(), 1);
    press_yes(0);
    add("a", false, 1);
    unsafe { pf_fail(-3) };
    assert_eq!(rows(), vec![".. /", "LIST ERROR -3"]);
    press_no();
    unsafe { pf_list_result(-13) };
    press_yes(0);
    assert_eq!(rows(), vec![".. /", "LIST ERROR -13"]);
}

#[test]
fn the_rows_are_taken_on_the_first_listing_and_given_back_at_fini() {
    let _g = start();
    unsafe { pf_arena_full(1) };
    press_yes(0);
    assert_eq!(rows(), vec!["..  /", "LIST ERROR -8"], "no room for the rows");
    press_no();
    unsafe { pf_arena_full(0) };
    browse(&[("ok", false, 1024)]);
    assert_eq!(rows(), vec!["..  /", "  ok 1K"]);
    press_no();
    browse(&[("ok", false, 1024)]);
    assert_eq!(unsafe { pf_arena_blocks() }, 1, "one block for every listing");
    unsafe { pf_fini() };
    assert_eq!(unsafe { pf_arena_blocks() }, 0);
}

#[test]
fn folders_open_and_no_goes_up_then_out_at_the_root() {
    let _g = start();
    browse(&[("DRUMS", true, 0)]);
    let calls = unsafe { pf_list_calls() };
    press_yes(1);
    assert_eq!(list_dir(), "DRUMS");
    assert_eq!(unsafe { pf_list_calls() }, calls + 1);
    assert_eq!(rows(), vec!["READING..."]);
    add("KICKS", true, 0);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(list_dir(), "DRUMS/KICKS");
    add("K1", false, 2048);
    unsafe { pf_finish() };
    assert_eq!(rows(), vec![".. /DRUMS/KICKS", "K1 2K"]);
    // NO goes up one folder at a time and stays in the browser
    press_no();
    assert_eq!((list_dir().as_str(), depth()), ("DRUMS", 2));
    // the ".." row does the same (it is there once the listing is complete)
    unsafe { pf_finish() };
    press_yes(0);
    assert_eq!((list_dir().as_str(), depth()), ("", 2));
    // at the root NO and ".." leave the browser for the pool list
    press_no();
    assert_eq!(depth(), 1);
    assert_eq!(title(), "SAMPLES");
    press_yes(0);
    unsafe { pf_finish() };
    press_yes(0);
    assert_eq!(depth(), 1);
}

#[test]
fn a_new_folder_cancels_the_listing_that_still_runs() {
    let _g = start();
    press_yes(0);
    let c0 = unsafe { pf_cancels() };
    press_no(); // leaves while reading
    assert_eq!(unsafe { pf_cancels() }, c0 + 1);
    press_yes(0);
    add("D", true, 0);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(
        unsafe { pf_cancels() },
        c0 + 1,
        "a finished listing is not cancelled"
    );
    // a notification of the old ticket changes nothing
    unsafe { pf_stale_notify() };
    assert_eq!(rows(), vec!["READING..."]);
}

#[test]
fn yes_on_a_file_loads_it_into_the_slot_picks_the_slot_and_closes_the_whole_flow() {
    let _g = start_at(5);
    browse_slot(5, &[("DRUMS", true, 0)]);
    press_yes(1);
    add("KICK_01", false, 90 * 1024);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(unsafe { pf_sets() }, 1);
    assert_eq!(last_path(), "DRUMS/KICK_01");
    assert_eq!(
        unsafe { pf_last_index() },
        5,
        "the slot the click was on, not the first free one"
    );
    assert_eq!(
        (unsafe { pf_picks() }, unsafe { pf_last_pick() }),
        (1, 5),
        "the slot goes to the machine"
    );
    assert_eq!(
        depth(),
        0,
        "browser and list closed in one step: back on the page"
    );
    assert!(toasts().is_empty());
    // the next open marks the slot when the machine passes the new SMP value
    unsafe { pf_open_pool(5, 1) };
    assert_eq!(entry(5), "05>KICK_01 QUEUED");
    assert_eq!(entry(0), "00 -");
}

// The pool closes a view that a key press asked to close when the key is released: the pick must wait for that, so the machine sets SMP with the page on top (the stock setter
// records a p-lock instead of the base value while a step key is held and the page is on top; found on the device with a held TRIG).
#[test]
fn the_pick_waits_until_the_screen_is_gone() {
    let _g = start_at(5);
    unsafe { ps_defer_close(1) };
    browse_slot(5, &[("DRUMS", true, 0)]);
    press_yes(1);
    add("KICK_01", false, 90 * 1024);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(unsafe { pf_sets() }, 1, "the file is loaded at once");
    assert_eq!(
        unsafe { pf_picks() },
        0,
        "the view is closing, not gone: nothing is picked yet"
    );
    unsafe { ps_gone() };
    assert_eq!(
        (unsafe { pf_picks() }, unsafe { pf_last_pick() }),
        (1, 5),
        "gone: the slot goes to the machine, once"
    );
}

#[test]
fn each_slot_takes_its_own_file_and_a_filled_slot_is_replaced() {
    let _g = start();
    browse_slot(0, &[("A", false, 1024), ("B", false, 1024)]);
    press_yes(1);
    assert_eq!(unsafe { pf_last_pick() }, 0);
    unsafe { pf_open_pool(0, 1) };
    browse_slot(1, &[("A", false, 1024), ("B", false, 1024)]);
    press_yes(2);
    assert_eq!(unsafe { pf_last_pick() }, 1);
    unsafe { pf_open_pool(1, 1) };
    assert_eq!(
        (entry(0).as_str(), entry(1).as_str()),
        ("00 A QUEUED", "01>B QUEUED")
    );
    // REPLACE on the filled slot 0 opens the browser again; the file replaces A
    replace_slot(0, &[("A", false, 1024), ("B", false, 1024)]);
    assert_eq!(depth(), 2);
    press_yes(2);
    assert_eq!(
        (unsafe { pf_last_index() }, unsafe { pf_last_pick() }),
        (0, 0)
    );
    assert_eq!((unsafe { pf_sets() }, unsafe { pf_picks() }), (3, 3));
    unsafe { pf_open_pool(0, 1) };
    assert_eq!(
        (entry(0).as_str(), entry(1).as_str()),
        ("00>B QUEUED", "01 B QUEUED")
    );
    assert_eq!(entry(2), "02 -");
}

#[test]
fn browsing_alone_adds_nothing_and_picks_nothing() {
    let _g = start();
    browse(&[("A", false, 1024)]);
    press_no();
    assert_eq!(unsafe { pf_sets() }, 0);
    assert_eq!(unsafe { pf_clears() }, 0);
    assert_eq!(unsafe { pf_picks() }, 0);
}

#[test]
fn a_folder_has_no_side_panel_and_a_file_has_add_and_info() {
    let _g = start();
    browse(&[("D", true, 0), ("S1", false, 4096)]);
    let before = depth();
    press_right(1); // the folder
    assert_eq!(depth(), before);
    press_right(2);
    assert_eq!(render(), vec!["SELECT", "INFO"]);
    choose_panel_row(0);
    assert_eq!((unsafe { pf_sets() }, last_path().as_str()), (1, "S1"));
    assert_eq!((depth(), unsafe { pf_picks() }), (0, 1));

    unsafe { pf_open_pool(0, 1) };
    browse_slot(1, &[("D", true, 0), ("S1", false, 4096)]);
    press_right(2);
    choose_panel_row(1);
    assert_eq!(title(), "INFO");
    assert_eq!(render(), vec!["S1", "S1", "SIZE 4096 BYTES"]);
}

#[test]
fn an_add_at_the_path_limit_is_refused_by_the_chooser_without_a_call() {
    let _g = start();
    // five folders of 47 bytes make a 239-byte path; a 20-byte file over 255 is too long
    let dir = "d".repeat(47);
    press_yes(0);
    for _ in 0..5 {
        add(&dir, true, 0);
        unsafe { pf_finish() };
        press_yes(1);
    }
    assert_eq!(list_dir().len(), 5 * 47 + 4);
    add(&"f".repeat(20), false, 1024);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(unsafe { pf_sets() }, 0);
    assert_eq!(unsafe { pf_picks() }, 0);
    assert_eq!(depth(), 0, "the flow is closed");
    assert_message("SAMPLES", "PATH TOO LONG OR BAD");
    // a file that just fits is passed on (the browser reopens in the same folder)
    unsafe { pf_open_pool(0, 1) };
    press_yes(0);
    add(&"g".repeat(15), false, 1024);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(unsafe { pf_sets() }, 1);
    assert_eq!(last_path().len(), 255);
    assert_eq!(depth(), 0);
}

#[test]
fn a_refusal_closes_the_flow_shows_the_text_on_the_page_and_picks_nothing() {
    let _g = session();
    unsafe {
        pf_reset();
        track(0, READY, "OLD", 48000, 48000, 2);
        pf_init(1);
        pf_open_pool(0, 1);
        pf_set_result(E_SEL_PATH);
    }
    replace_slot(0, &[("NEW", false, 1024)]);
    press_yes(1);
    assert_eq!(unsafe { pf_sets() }, 1);
    assert_eq!(depth(), 0, "back on the page");
    assert_message("SAMPLES", "PATH TOO LONG OR BAD");
    assert_eq!(unsafe { pf_picks() }, 0);
    // the next list shows the old slot unchanged
    unsafe { pf_open_pool(0, 1) };
    assert_eq!(entry(0), "00>OLD S 1.0s");
    // the next load that works picks its slot
    unsafe { pf_set_result(0) };
    browse_slot(1, &[("NEW", false, 1024)]);
    press_yes(1);
    assert_eq!(unsafe { pf_last_pick() }, 1);
    assert_eq!(depth(), 0);
}

#[test]
fn a_device_without_a_pool_says_so_on_the_page() {
    let _g = start();
    unsafe { pf_set_result(E_CONTRACT) };
    browse(&[("A", false, 1024)]);
    press_yes(1);
    assert_message("SAMPLES", "NO SAMPLE POOL");
    assert_eq!(depth(), 0);
}

#[test]
fn yes_on_an_empty_slot_opens_the_browser_and_picks_nothing_yet() {
    let _g = start();
    press_yes(7);
    assert_eq!(
        (unsafe { pf_picks() }, depth(), title().as_str()),
        (0, 2, "/")
    );
    unsafe { pf_finish() };
    assert_eq!(rows()[0], ".. /");
    press_no(); // back to the slot list
    assert_eq!(depth(), 1);
    assert_eq!(unsafe { pf_sets() }, 0);
    assert!(toasts().is_empty());
}

/// A pool with a slot in each state, the list open.
fn pool_of_states() -> std::sync::MutexGuard<'static, ()> {
    let g = session();
    unsafe {
        pf_reset();
        track(1, READY, "DRUMS/KICKS/K1.WAV", 100, 48000, 1);
        track(2, QUEUED, "Q.WAV", 0, 0, 0);
        track(3, LOADING, "L.WAV", 0, 0, 0);
        track(4, E_NOT_FOUND, "GONE/G.WAV", 0, 0, 0);
        track(5, E_FORMAT, "B.WAV", 0, 0, 0);
        track(6, E_TOO_BIG, "BIG.WAV", 0, 0, 0);
        track(7, E_LOST, "LOST.WAV", 0, 0, 0);
        track(8, E_READ, "R.WAV", 0, 0, 0);
        pf_init(1);
        pf_open_pool(0, 1);
    }
    g
}

#[test]
fn yes_on_a_slot_that_holds_or_loads_a_sample_selects_it_and_loads_nothing() {
    for slot in [1usize, 2, 3] {
        let _g = pool_of_states();
        press_yes(slot);
        assert_eq!(
            depth(),
            0,
            "the whole flow closed in one step (slot {slot})"
        );
        assert_eq!(
            (unsafe { pf_picks() }, unsafe { pf_last_pick() }),
            (1, slot as i32)
        );
        assert_eq!(unsafe { pf_sets() }, 0, "no load");
        assert_eq!(unsafe { pf_clears() }, 0);
        assert!(toasts().is_empty());
    }
}

#[test]
fn yes_on_a_slot_with_an_error_or_no_sample_opens_the_browser() {
    for slot in [0usize, 4, 5, 6, 7, 8] {
        let _g = pool_of_states();
        press_yes(slot);
        assert_eq!(depth(), 2, "slot {slot} has nothing to select");
        assert_eq!((unsafe { pf_picks() }, unsafe { pf_sets() }), (0, 0));
    }
}

#[test]
fn a_selected_slot_that_is_still_loading_is_watched_to_its_end() {
    // it fails: one message, and the list is not kept open by it
    let _g = pool_of_states();
    press_yes(3);
    assert_eq!(depth(), 0);
    unsafe { pf_status(3, E_FORMAT) };
    advance_ms(250);
    assert_message("LOAD FAILED", "NEEDS PCM16 48K WAV");
    advance_ms(1000);
    assert!(dialog().is_none(), "one message");
    assert!(tick_periods().is_empty());
    // it becomes ready: no message
    unsafe { pf_open_pool(0, 1) };
    press_yes(2);
    unsafe { pf_status(2, READY) };
    advance_ms(1000);
    assert!(dialog().is_none());
    assert!(tick_periods().is_empty());
}

#[test]
fn browse_does_nothing_when_no_list_is_open() {
    let _g = start();
    press_no();
    assert_eq!(depth(), 0);
    unsafe { dk_chooser_browse(0) };
    assert_eq!(depth(), 0);
}

#[test]
fn selecting_without_a_pick_callback_still_closes_the_flow() {
    let _g = session();
    unsafe {
        pf_reset();
        track(1, READY, "A", 100, 48000, 1);
        pf_init(1);
        pf_open_pool(0, 0);
    }
    press_yes(1);
    assert_eq!((depth(), unsafe { pf_picks() }), (0, 0));
}

#[test]
fn selecting_writes_no_setting() {
    let _g = session();
    unsafe {
        pf_reset();
        assert_eq!(pf_init_stored(), 0);
        pf_open_pool(0, 1);
    }
    browse_slot(5, &[("A", false, 1024)]);
    press_yes(1);
    unsafe { pf_put_result(-67) }; // a put would now fail and show a toast
    unsafe { pf_open_pool(5, 1) };
    press_yes(5);
    assert_eq!((depth(), unsafe { pf_last_pick() }), (0, 5));
    assert_eq!(stored("pool.5").as_deref(), Some("A"));
    assert_eq!((unsafe { pf_removes() }, toasts().len()), (0, 0));
}

#[test]
fn right_on_a_slot_in_use_gives_replace_clear_info_and_on_an_empty_slot_clear_info() {
    for slot in [1usize, 2, 3, 4, 5, 6, 7, 8] {
        let _g = pool_of_states();
        press_right(slot);
        assert_eq!(render(), vec!["REPLACE", "CLEAR", "INFO"], "slot {slot}");
    }
    let _g = pool_of_states();
    press_right(0);
    assert_eq!(render(), vec!["CLEAR", "INFO"]);
}

#[test]
fn replace_opens_the_browser_for_that_slot_and_a_file_replaces_it() {
    let _g = pool_of_states();
    replace_slot(1, &[("K2.WAV", false, 2048)]);
    assert_eq!(title(), "/DRUMS/KICKS", "the folder bar of the browser");
    press_yes(1);
    assert_eq!(
        (unsafe { pf_last_index() }, last_path().as_str()),
        (1, "DRUMS/KICKS/K2.WAV")
    );
    assert_eq!((depth(), unsafe { pf_last_pick() }), (0, 1));
}

#[test]
fn the_browser_of_a_slot_with_a_file_opens_in_its_folder_on_that_file() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    assert_eq!(list_dir(), "DRUMS/KICKS");
    // nothing to move to until the listing ends: the screen has no row (count is 0), and no status text while the file is searched for
    assert_eq!(rows(), Vec::<String>::new());
    add("A.WAV", false, 10);
    add("SUB", true, 0);
    add("K1.WAV", false, 2048);
    add("Z.WAV", false, 30);
    unsafe { pf_partial() };
    assert_eq!(cursor(), 0, "the listing is not complete yet");
    unsafe { pf_finish() };
    // the folder first, then A.WAV, K1.WAV, Z.WAV after the ".." row
    assert_eq!(rows()[3].trim_start().split(' ').next(), Some("K1.WAV"));
    assert_eq!(cursor(), 3);
}

#[test]
fn an_error_slot_browses_to_its_file_too() {
    let _g = pool_of_states();
    press_yes(5);
    assert_eq!(list_dir(), "");
    add("A.WAV", false, 10);
    add("B.WAV", false, 10);
    unsafe { pf_finish() };
    assert_eq!(cursor(), 2, "B.WAV");
}

#[test]
fn a_file_that_is_not_in_the_listing_leaves_the_cursor_on_the_first_row() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    add("A.WAV", false, 10);
    add("Z.WAV", false, 10);
    unsafe { pf_finish() };
    assert_eq!(cursor(), 0);
}

#[test]
fn the_cursor_goes_to_the_name_and_a_folder_of_that_name_is_not_the_file() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    add("K1.WAV", true, 0);
    add("Z.WAV", false, 10);
    add("K1.WAV.BAK", false, 10);
    unsafe { pf_finish() };
    assert_eq!(cursor(), 0, "only a file of that exact name counts");
}

#[test]
fn a_folder_that_is_gone_goes_up_to_the_nearest_one_that_lists() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    assert_eq!(list_dir(), "DRUMS/KICKS");
    unsafe { pf_fail(E_NOT_FOUND) };
    assert_eq!(list_dir(), "DRUMS", "one folder up");
    unsafe { pf_fail(E_NOT_FOUND) };
    assert_eq!(list_dir(), "", "the root");
    add("X.WAV", false, 10);
    unsafe { pf_finish() };
    assert_eq!((depth(), cursor()), (2, 0));
    assert_eq!(rows()[0], ".. /");
}

#[test]
fn a_folder_that_exists_and_lists_empty_is_not_left() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    unsafe { pf_finish() }; // DRUMS/KICKS exists and holds nothing
    assert_eq!(list_dir(), "DRUMS/KICKS");
    assert_eq!(rows(), vec![".. /DRUMS/KICKS", "NO SAMPLES HERE"]);
}

#[test]
fn the_dotdot_row_while_the_start_listing_runs_ends_the_search_for_the_file() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    press_no(); // NO while the first listing runs: up to DRUMS (the ".." row shows once a listing is complete)
    assert_eq!(list_dir(), "DRUMS");
    add("K1.WAV", false, 10); // a file of the same name in the parent folder
    unsafe { pf_finish() };
    assert_eq!(
        cursor(),
        0,
        "the cursor does not go to a file of the same name"
    );
}

#[test]
fn at_the_root_a_gone_folder_shows_the_list_error() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    unsafe { pf_fail(E_NOT_FOUND) };
    unsafe { pf_fail(E_NOT_FOUND) };
    unsafe { pf_fail(E_NOT_FOUND) };
    assert_eq!(list_dir(), "");
    assert_eq!(rows(), vec![".. /", "LIST ERROR -1"]);
}

#[test]
fn another_listing_error_is_shown_and_does_not_go_up() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    unsafe { pf_fail(E_READ) };
    assert_eq!(list_dir(), "DRUMS/KICKS");
    assert_eq!(rows(), vec![".. /DRUMS/KICKS", "LIST ERROR -3"]);
}

#[test]
fn a_listing_that_fails_to_start_goes_up_to_the_root() {
    let _g = pool_of_states();
    unsafe { pf_list_result(E_NOT_FOUND) };
    press_right(1);
    choose_panel_row(0);
    assert_eq!(list_dir(), "");
    assert_eq!(rows(), vec![".. /", "LIST ERROR -1"]);
}

#[test]
fn no_goes_up_from_the_start_folder_to_the_root_and_out() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    add("K1.WAV", false, 10);
    unsafe { pf_finish() };
    press_no();
    assert_eq!((depth(), list_dir().as_str()), (2, "DRUMS"));
    press_no();
    assert_eq!((depth(), list_dir().as_str()), (2, ""));
    press_no();
    assert_eq!((depth(), title().as_str()), (1, "SAMPLES"));
}

#[test]
fn no_while_the_start_listing_runs_goes_up_and_the_cursor_is_not_placed() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    press_no();
    assert_eq!(list_dir(), "DRUMS");
    add("KICKS", true, 0);
    add("A", true, 0);
    unsafe { pf_finish() };
    assert_eq!(rows()[1..], ["> A", "> KICKS"]);
    assert_eq!(cursor(), 0, "the file name is not looked for any more");
}

#[test]
fn a_file_past_the_row_limit_leaves_the_cursor_on_the_first_row() {
    let _g = pool_of_states();
    press_right(1);
    choose_panel_row(0);
    for i in 0..130 {
        add(&format!("A{i:03}.WAV"), false, 10);
    }
    add("K1.WAV", false, 10); // sorts after the 128 kept
    unsafe { pf_finish() };
    assert_eq!(cursor(), 0);
    assert!(rows().last().unwrap().ends_with("MORE"));
}

#[test]
fn an_empty_slot_opens_where_the_browser_was_last() {
    let _g = pool_of_states();
    press_yes(9);
    add("D", true, 0);
    unsafe { pf_finish() };
    press_yes(1);
    add("S.WAV", false, 10);
    unsafe { pf_finish() };
    press_yes(1); // loads into slot 9; the flow closes in D
    unsafe { pf_open_pool(0, 1) };
    press_yes(10);
    assert_eq!(list_dir(), "D");
}

#[test]
fn no_in_the_list_returns_to_the_page_without_a_pick() {
    let _g = start();
    press_no();
    assert_eq!((depth(), unsafe { pf_picks() }), (0, 0));
}

#[test]
fn a_click_without_a_pick_callback_still_lists_and_loads() {
    let _g = session();
    unsafe {
        pf_reset();
        pf_init(1);
        pf_open_pool(-1, 0);
    }
    browse(&[("A", false, 1024)]);
    press_yes(1);
    assert_eq!(unsafe { pf_sets() }, 1);
    assert_eq!(unsafe { pf_picks() }, 0);
    assert_eq!(depth(), 0, "the flow still closes");
    unsafe { pf_open_pool(0, 0) };
    assert_eq!(entry(0), "00>A QUEUED");
}

/// The old list refreshed on a 250 ms timer while a load ran. The screen pulls its rows every frame, so a load that moves on shows at the next pull with no refresh and no timer.
#[test]
fn a_load_that_moves_on_shows_at_the_next_pull_with_no_timer() {
    let _g = session();
    unsafe {
        pf_reset();
        track(0, QUEUED, "A", 0, 0, 0);
        pf_init(1);
        pf_open_pool(0, 1);
    }
    assert!(tick_periods().is_empty(), "the list runs no timer");
    assert_eq!(entry(0), "00>A QUEUED");
    unsafe { pf_status(0, LOADING) };
    assert_eq!(entry(0), "00>A LOADING...");
    unsafe { pf_track(0, READY, c("A").as_ptr(), 24000, 48000, 1) };
    assert_eq!(entry(0), "00>A M 0.5s");
    unsafe { pf_status(0, E_POOL) };
    assert_eq!(entry(0), "00>A !POOL FULL", "an error shows the same way");
    assert!(tick_periods().is_empty());
}

#[test]
fn only_the_watch_of_a_pick_runs_a_timer_and_it_ends_with_the_load() {
    let _g = start();
    unsafe { pf_status(0, LOADING) };
    unsafe { pf_open_pool(0, 1) };
    assert!(
        tick_periods().is_empty(),
        "no timer for a list that shows a load"
    );
    replace_slot(0, &[("A", false, 1024)]);
    press_yes(1);
    assert_eq!(depth(), 0);
    assert_eq!(tick_periods(), vec![250], "the watch of the pick");
    unsafe { pf_status(0, READY) };
    advance_ms(250);
    assert!(tick_periods().is_empty());
}

#[test]
fn leaving_the_pool_list_leaves_no_timer_behind() {
    let _g = start();
    unsafe { pf_status(0, LOADING) };
    browse_slot(1, &[]);
    press_no();
    press_no(); // browser, then the pool list
    assert_eq!(depth(), 0);
    advance_ms(250);
    assert!(tick_periods().is_empty());
    unsafe { pf_fini() };
}

#[test]
fn without_a_timer_capability_the_rows_still_show_the_state_on_the_next_key() {
    let _g = session();
    set_cap(CAP_TICK, false);
    unsafe {
        pf_reset();
        track(0, LOADING, "A", 0, 0, 0);
        pf_init(1);
        pf_open_pool(0, 1);
    }
    assert_eq!(entry(0), "00>A LOADING...");
    assert!(tick_periods().is_empty());
}

#[test]
fn clear_removes_the_entry_with_one_press_and_leaves_a_hole() {
    let _g = session();
    unsafe {
        pf_reset();
        track(2, READY, "A", 100, 48000, 1);
        track(3, READY, "B", 100, 48000, 1);
        pf_init(1);
        pf_open_pool(0, 1);
    }
    press_right(2);
    assert_eq!(render(), vec!["REPLACE", "CLEAR", "INFO"]);
    choose_panel_row(1);
    assert_eq!(unsafe { pf_clears() }, 1);
    assert_eq!(entry(2), "02 -");
    assert_eq!(entry(3), "03 B M 0.0s", "the next entry keeps its index");
}

fn stored(key: &str) -> Option<String> {
    let p = unsafe { pf_stored(c(key).as_ptr()) };
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}
fn store(key: &str, value: &str) {
    unsafe { pf_store(c(key).as_ptr(), c(value).as_ptr()) }
}

#[test]
fn a_loaded_entry_is_kept_in_the_settings_and_a_cleared_one_is_removed() {
    let _g = session();
    unsafe {
        pf_reset();
        assert_eq!(pf_init_stored(), 0);
        pf_open_pool(0, 1);
    }
    browse_slot(5, &[("DRUMS", true, 0)]);
    press_yes(1);
    add("KICK_01", false, 1024);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(stored("pool.5").as_deref(), Some("DRUMS/KICK_01"));
    assert_eq!(stored("pool.0"), None);
    unsafe { pf_open_pool(5, 1) };
    press_right(5);
    choose_panel_row(1);
    assert_eq!(stored("pool.5"), None);
    assert_eq!(unsafe { pf_removes() }, 1);
}

#[test]
fn a_refused_settings_write_leaves_the_entry_loaded_and_the_key_absent() {
    let _g = session();
    unsafe {
        pf_reset();
        pf_init_stored();
        pf_store(c("pool.0").as_ptr(), c("A").as_ptr());
        pf_put_result(-67); // E_SET_FULL
        pf_open_pool(0, 1);
    }
    browse(&[("B", false, 1024)]);
    press_yes(1);
    assert_eq!(unsafe { pf_picks() }, 1, "the pick went through");
    assert_eq!(unsafe { pf_sets() }, 1);
    assert_eq!(
        stored("pool.0"),
        None,
        "the old path A is not left under the key"
    );
    assert_eq!(toasts(), vec!["SETTINGS FULL"]);
}

#[test]
fn a_full_record_shows_one_toast_per_streak() {
    let _g = session();
    unsafe {
        pf_reset();
        pf_init_stored();
        pf_put_result(-67);
        pf_open_pool(0, 1);
    }
    browse(&[("A", false, 1024)]);
    press_yes(1);
    unsafe { pf_open_pool(0, 1) };
    browse_slot(1, &[("B", false, 1024)]);
    press_yes(1);
    assert_eq!(toasts(), vec!["SETTINGS FULL"]);
}

#[test]
fn init_sets_the_stored_entries_and_clears_the_rest() {
    let _g = session();
    unsafe {
        pf_reset();
        // an older list is still in the pool: entry 1 (not stored) and entry 3 (stored again)
        track(1, READY, "OLD/ONE", 100, 48000, 1);
        track(3, READY, "OLD/THREE", 100, 48000, 1);
    }
    store("pool.3", "NEW/THREE");
    store("pool.7", "NEW/SEVEN");
    unsafe {
        assert_eq!(pf_init_stored(), 0);
        assert_eq!(pf_sets(), 2);
        assert_eq!(pf_clears(), 1, "only the entry without a key");
        assert_eq!(pf_last_index(), 7);
        pf_open_pool(-1, 1);
    }
    assert_eq!(entry(1), "01 -");
    assert_eq!(entry(3), "03 THREE QUEUED");
    assert_eq!(entry(7), "07 SEVEN QUEUED");
    assert_eq!(entry(0), "00 -");
}

#[test]
fn without_a_settings_handle_init_changes_nothing_in_the_pool() {
    let _g = session();
    unsafe {
        pf_reset();
        track(1, READY, "A", 100, 48000, 1);
        assert_eq!(pf_init(1), 0);
        assert_eq!((pf_sets(), pf_clears()), (0, 0));
    }
}

/// The INFO page pulls its lines: the longest legal path (255 bytes) and a name of 47 characters show whole, and the page always opens.
#[test]
fn the_info_page_always_opens_even_for_the_longest_path() {
    let _g = session();
    let long = format!("{}/{}", "D".repeat(200), "N".repeat(47));
    unsafe {
        pf_reset();
        track(2, READY, &long, 100, 48000, 1);
        pf_init(1);
        pf_open_pool(0, 1);
    }
    press_right(2);
    choose_panel_row(2);
    assert_eq!(title(), "INFO");
    let page = render();
    assert_eq!(page[1], "N".repeat(47), "the name");
    assert_eq!(page[2], long, "the whole path, no cut");
    assert_eq!(page.last().unwrap(), "STATE READY");
}

#[test]
fn entry_info_page_shows_index_name_path_format_and_state() {
    let _g = session();
    unsafe {
        pf_reset();
        track(2, READY, "DRUMS/KICKS/KICK808", 57600, 48000, 2);
        track(3, E_FORMAT, "X/BAD", 0, 0, 0);
        track(4, LOADING, "L", 0, 0, 0);
        pf_init(1);
        pf_open_pool(0, 1);
    }
    press_right(2);
    choose_panel_row(2);
    assert_eq!(title(), "INFO");
    assert_eq!(
        render(),
        vec![
            "SAMPLE 2",
            "KICK808",
            "DRUMS/KICKS/KICK808",
            "STEREO 48000 HZ",
            "57600 FRAMES",
            "LENGTH 1.2s",
            "STATE READY"
        ]
    );
    press_no();
    press_right(3);
    choose_panel_row(2);
    assert_eq!(
        render(),
        vec!["SAMPLE 3", "BAD", "X/BAD", "STATE", "NEEDS PCM16 48K WAV"]
    );
    press_no();
    press_right(4);
    choose_panel_row(2);
    assert_eq!(render().last().unwrap(), "STATE LOADING");
    press_no();
    press_right(9);
    choose_panel_row(1);
    assert_eq!(render(), vec!["SAMPLE 9", "EMPTY"]);
}

// ---- the chooser component (a toy slot list, no sample pool) ----

fn toy(current: i32, with_text: bool) -> std::sync::MutexGuard<'static, ()> {
    let g = session();
    unsafe {
        pf_reset();
        assert_eq!(cf_init(), 0);
        assert_eq!(cf_open(current, with_text as c_int), 0);
    }
    g
}
fn toy_fill_path() -> String {
    unsafe { CStr::from_ptr(cf_last_fill()) }
        .to_string_lossy()
        .into_owned()
}

#[test]
fn the_chooser_marks_the_current_row_and_the_cursor_starts_on_it() {
    let _g = toy(3, false);
    assert_eq!(title(), "TOY");
    assert_eq!(rows(), vec![" r0", " r1", " r2", ">r3", " r4"]);
    assert_eq!(cursor(), 3);
    unsafe {
        pf_fini();
        pf_reset();
        cf_init();
        assert_eq!(cf_open(-1, 0), 0);
    }
    assert_eq!(cursor(), 0, "no current slot: the top");
}

#[test]
fn yes_on_a_slot_opens_the_browser_and_calls_nothing() {
    let _g = toy(1, false);
    press_yes(4);
    assert_eq!(depth(), 2, "the browser is over the list");
    unsafe { pf_finish() };
    assert_eq!(rows()[0], ".. /");
    assert_eq!(
        (unsafe { cf_done_calls() }, unsafe { cf_fill_calls() }),
        (0, 0)
    );
    assert!(toasts().is_empty());
}

#[test]
fn a_file_is_filled_into_the_slot_and_closes_both_levels_in_one_press() {
    let _g = toy(0, false);
    press_yes(2);
    add("SNARES", true, 0);
    unsafe { pf_finish() };
    press_yes(1);
    add("S1", false, 2048);
    unsafe { pf_finish() };
    assert_eq!(depth(), 2);
    press_yes(1);
    assert_eq!(toy_fill_path(), "SNARES/S1");
    assert_eq!(
        (unsafe { cf_fill_calls() }, unsafe { cf_last_slot() }),
        (1, 2)
    );
    assert_eq!(
        (unsafe { cf_done_calls() }, unsafe { cf_last_done() }),
        (1, 2)
    );
    assert_eq!(depth(), 0, "all levels closed");
    assert!(toasts().is_empty());
}

#[test]
fn no_goes_back_one_level_and_calls_nothing() {
    let _g = toy(0, false);
    press_yes(0);
    add("D", true, 0);
    unsafe { pf_finish() };
    press_yes(1);
    assert_eq!(list_dir(), "D");
    press_no(); // up a folder
    assert_eq!((depth(), list_dir().as_str()), (2, ""));
    press_no(); // out of the browser, back to the slot list
    assert_eq!((depth(), title().as_str()), (1, "TOY"));
    assert_eq!(cursor(), 0);
    press_no(); // out of the list
    assert_eq!(depth(), 0);
    assert_eq!(
        (unsafe { cf_done_calls() }, unsafe { cf_fill_calls() }),
        (0, 0)
    );
    assert!(toasts().is_empty());
}

#[test]
fn an_error_closes_the_flow_and_shows_its_text_on_the_page() {
    let _g = toy(0, true);
    unsafe { cf_fill_result(-16) };
    browse(&[("A", false, 1024)]);
    press_yes(1);
    assert_eq!(depth(), 0, "closed");
    assert_message("TOY", "TOY FAILED");
    assert_eq!(unsafe { cf_done_calls() }, 0, "done is for a result only");
}

#[test]
fn an_error_without_a_text_callback_shows_the_code() {
    let _g = toy(0, false);
    unsafe { cf_fill_result(-7) };
    browse(&[("A", false, 1024)]);
    press_yes(1);
    assert_eq!(depth(), 0);
    assert_message("TOY", "ERROR -7");
}

#[test]
fn the_side_panel_opens_on_every_slot() {
    let _g = toy(0, false);
    let d = depth();
    press_right(3);
    assert_eq!(
        (depth(), unsafe { cf_panel_entry() }),
        (d, 3),
        "the panel is not a view"
    );
    assert_eq!(render(), vec!["ONE"]);
}

#[test]
fn a_panel_label_is_copied_at_the_call_and_cut_to_the_row() {
    let _g = toy(0, false);
    unsafe { cf_local_labels() };
    press_right(3);
    assert_eq!(render(), vec!["FIRST", "SECOND ROW, TOO", ""]);
    choose_panel_row(2);
    assert_eq!(unsafe { cf_panel_ran() }, 3, "a row without a text works");
}

#[test]
fn a_chooser_that_cannot_run_does_not_open() {
    let _g = session();
    unsafe {
        pf_reset();
        assert_eq!(cf_open(0, 0), -53, "init was not called");
    }
    assert_eq!(depth(), 0);
    unsafe {
        assert_eq!(cf_init(), 0);
        assert_eq!(cf_open_without_fill(), -48, "no fill callback");
    }
    assert_eq!(depth(), 0);
    unsafe {
        ps_refuse_open(1);
        assert_eq!(cf_open(0, 0), -8, "no view");
    }
    assert_eq!(depth(), 0);
}

// ---- the pure functions ----

fn text(f: impl FnOnce(*mut c_char)) -> String {
    let mut b = [0 as c_char; 64];
    f(b.as_mut_ptr());
    unsafe { CStr::from_ptr(b.as_ptr()) }
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn truncation_keeps_start_and_end() {
    let t = |n: &str, max| text(|o| unsafe { dk_text_trunc(o, c(n).as_ptr(), max) });
    assert_eq!(t("KICK", 10), "KICK");
    assert_eq!(t("ABCDEFGHIJ", 10), "ABCDEFGHIJ");
    assert_eq!(t("ABCDEFGHIJK", 10), "ABCDE~HIJK");
    assert_eq!(t("ABCDEFGHIJK", 10).len(), 10);
    assert_eq!(t("ABCDEFGHIJK", 2), "AB");
    assert_eq!(t("ABCDEFGHIJK", 0), "");
}

#[test]
fn size_and_length_text() {
    let s = |b| text(|o| unsafe { dk_text_size(o, b) });
    assert_eq!(
        (
            s(0).as_str(),
            s(1).as_str(),
            s(1024).as_str(),
            s(1025).as_str()
        ),
        ("0K", "1K", "1K", "2K")
    );
    assert_eq!(s(999 * 1024), "999K");
    assert_eq!(s(1024 * 1024), "1.0M");
    assert_eq!(s(5 * 1024 * 1024 / 2), "2.5M");
    assert_eq!(s(u32::MAX), "4096.0M");
    let l = |f, r| text(|o| unsafe { dk_text_secs(o, f, r) });
    assert_eq!(l(57600, 48000), "1.2s");
    assert_eq!(l(0, 48000), "0.0s");
    assert_eq!(l(48000 * 99, 48000), "99.0s");
    assert_eq!(l(48000 * 123, 48000), "123s");
    assert_eq!(l(5, 0), "0.0s");
}

#[test]
fn path_join_and_parent() {
    let j = |d: &str, l: &str| {
        let mut b = [0 as c_char; 300];
        let n = unsafe { dk_path_join(b.as_mut_ptr(), 300, c(d).as_ptr(), c(l).as_ptr()) };
        (
            n,
            unsafe { CStr::from_ptr(b.as_ptr()) }
                .to_str()
                .unwrap()
                .to_string(),
        )
    };
    assert_eq!(j("", "A"), (1, "A".into()));
    assert_eq!(j("A/B", "C"), (5, "A/B/C".into()));
    // 255 bytes fit, 256 do not
    let d = "d".repeat(200);
    assert_eq!(j(&d, &"f".repeat(54)).0, 255);
    assert_eq!(j(&d, &"f".repeat(55)).0, 0);
    assert_eq!(j("A", "").0, 0);
    let mut b = [0 as c_char; 8];
    assert_eq!(
        unsafe { dk_path_join(b.as_mut_ptr(), 4, c("AB").as_ptr(), c("C").as_ptr()) },
        0,
        "cap"
    );

    let p = |s: &str| {
        let mut b = [0 as c_char; 64];
        for (i, ch) in s.bytes().enumerate() {
            b[i] = ch as c_char;
        }
        let r = unsafe { dk_path_parent(b.as_mut_ptr()) };
        (
            r,
            unsafe { CStr::from_ptr(b.as_ptr()) }
                .to_str()
                .unwrap()
                .to_string(),
        )
    };
    assert_eq!(p("A/B/C"), (1, "A/B".into()));
    assert_eq!(p("A"), (1, "".into()));
    assert_eq!(p(""), (0, "".into()));
}

// ---- the watch of a pick: a load that fails after the flow has closed shows one message ----

extern "C" {
    fn pf_free(frames: i32, busy_calls: c_int);
    fn pf_free_calls() -> c_int;
    fn dk_sample_slot_fail_text(out: *mut c_char, code: c_int, need_bytes: u32, free_frames: i32);
}

fn fail_text(code: i32, need: u32, free: i32) -> String {
    let mut out = [0 as c_char; 32];
    unsafe { dk_sample_slot_fail_text(out.as_mut_ptr(), code, need, free) };
    unsafe { CStr::from_ptr(out.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

/// A pick of `size` bytes into `slot`: the flow closes with the load queued.
fn pick(slot: usize, size: u32) {
    if depth() == 0 {
        unsafe { pf_open_pool(0, 1) };
    }
    browse_slot(slot, &[("BIG", false, size)]);
    press_yes(1);
    assert_eq!(depth(), 0, "the flow is closed");
}

#[test]
fn the_failure_text_names_need_and_largest_free_block_for_too_big_and_the_reason_otherwise() {
    assert_eq!(
        fail_text(E_TOO_BIG, 3_250_000, 600_000),
        "NEED 3.1M MAX 1.1M"
    );
    assert_eq!(fail_text(E_TOO_BIG, 3_250_000, 0), "NEED 3.1M MAX 0K");
    assert_eq!(fail_text(E_TOO_BIG, 3_250_000, -12), "NEED 3.1M");
    assert_eq!(fail_text(E_TOO_BIG, 0, 600_000), "DOES NOT FIT THE POOL");
    assert_eq!(
        fail_text(E_FORMAT, 3_250_000, 600_000),
        "NEEDS PCM16 48K WAV"
    );
    assert_eq!(fail_text(E_READ, 100, 5), "CARD READ FAILED");
    assert!(fail_text(E_TOO_BIG, 99_999_999, 99_999_999).len() <= 25);
}

#[test]
fn a_load_that_fails_after_the_pick_shows_one_message_with_need_and_max() {
    let _g = start();
    unsafe { pf_free(600_000, 0) };
    pick(1, 3_250_000);
    assert_eq!(unsafe { pf_last_pick() }, 1);
    assert!(dialog().is_none(), "nothing while the load runs");
    unsafe { pf_status(1, LOADING) };
    advance_ms(250);
    assert!(dialog().is_none());
    unsafe { pf_status(1, E_TOO_BIG) };
    advance_ms(250);
    assert_message("LOAD FAILED", "NEED 3.1M MAX 1.1M");
    // once: the sticky error stays in the row, the dialog does not come again
    advance_ms(2000);
    assert!(dialog().is_none());
    assert!(tick_periods().is_empty(), "the watch is over");
    unsafe { pf_open_pool(0, 1) };
    assert_eq!(entry(1), "01 BIG !TOO BIG");
    advance_ms(1000);
    assert!(dialog().is_none());
}

#[test]
fn another_error_shows_its_reason_and_a_successful_pick_shows_nothing() {
    let _g = start();
    pick(1, 2048);
    unsafe { pf_status(1, E_FORMAT) };
    advance_ms(250);
    assert_message("LOAD FAILED", "NEEDS PCM16 48K WAV");
    assert_eq!(
        unsafe { pf_free_calls() },
        0,
        "only TOO BIG asks for the free run"
    );
    // a later pick that loads clears the watch without a message
    pick(1, 2048);
    unsafe { pf_status(1, READY) };
    advance_ms(250);
    assert!(dialog().is_none());
    assert!(tick_periods().is_empty());
}

#[test]
fn a_free_run_the_backing_has_not_answered_is_asked_again_and_then_left_out() {
    let _g = start();
    unsafe { pf_free(600_000, 2) };
    pick(1, 3_250_000);
    unsafe { pf_status(1, E_TOO_BIG) };
    advance_ms(250);
    assert!(dialog().is_none(), "the first ask was busy");
    advance_ms(250);
    assert!(dialog().is_none());
    advance_ms(250);
    assert_message("LOAD FAILED", "NEED 3.1M MAX 1.1M");
    assert_eq!(unsafe { pf_free_calls() }, 3);
    // a backing that never answers: the message goes without the free run after 8 asks
    unsafe { pf_free(600_000, 100) };
    pick(1, 3_250_000);
    unsafe { pf_status(1, E_TOO_BIG) };
    advance_ms(250 * 8);
    assert_message("LOAD FAILED", "NEED 3.1M");
    assert!(tick_periods().is_empty());
}

#[test]
fn a_pick_whose_load_ends_while_the_list_is_open_shows_the_message_over_it() {
    let _g = start();
    unsafe { pf_free(0, 0) };
    pick(2, 1_000_000);
    unsafe { pf_open_pool(0, 1) };
    unsafe { pf_status(2, E_TOO_BIG) };
    advance_ms(250);
    assert_message("LOAD FAILED", "NEED 977K MAX 0K");
    advance_ms(250);
    assert_eq!(entry(2), "02 BIG !TOO BIG");
}

#[test]
fn two_failed_picks_show_two_messages_and_a_clear_ends_the_watch() {
    let _g = start();
    unsafe { pf_free(600_000, 0) };
    pick(1, 3_250_000);
    pick(2, 1_000_000);
    unsafe {
        pf_status(1, E_TOO_BIG);
        pf_status(2, E_TOO_BIG);
    }
    advance_ms(250);
    let (kind, a, b, _) = dialog().expect("a message");
    assert_eq!(
        (kind, a.as_str(), b.as_str()),
        (DialogKind::Message, "LOAD FAILED", "NEED 3.1M MAX 1.1M")
    );
    dismiss_message();
    assert_message("LOAD FAILED", "NEED 977K MAX 1.1M");
    // CLEAR on a slot that still loads ends its watch silently
    pick(3, 5_000_000);
    unsafe { pf_open_pool(0, 1) };
    press_right(3);
    choose_panel_row(1);
    advance_ms(250);
    assert!(dialog().is_none());
    assert!(tick_periods().is_empty());
}

fn split(path: &str, dir_cap: u32, leaf_cap: u32) -> Option<(String, String)> {
    let (mut d, mut l) = ([0 as c_char; 64], [0 as c_char; 64]);
    let ok = unsafe {
        dk_path_split(
            c(path).as_ptr(),
            d.as_mut_ptr(),
            dir_cap,
            l.as_mut_ptr(),
            leaf_cap,
        )
    };
    let s = |b: &[c_char; 64]| {
        unsafe { CStr::from_ptr(b.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    };
    (ok == 1).then(|| (s(&d), s(&l)))
}

#[test]
fn a_path_splits_into_its_folder_and_its_file() {
    let pair = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
    assert_eq!(split("A/B/K.WAV", 64, 64), pair("A/B", "K.WAV"));
    assert_eq!(split("K.WAV", 64, 64), pair("", "K.WAV"));
    assert_eq!(split("A/", 64, 64), pair("A", ""));
    assert_eq!(split("", 64, 64), None);
    assert_eq!(split("ABCD/K.WAV", 4, 64), None, "the folder needs 5 bytes");
    assert_eq!(split("ABCD/K.WAV", 5, 64), pair("ABCD", "K.WAV"));
    assert_eq!(
        split("A/K.WAV", 64, 5),
        pair("A", ""),
        "a name that does not fit is no name"
    );
}
