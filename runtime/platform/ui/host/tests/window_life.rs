//! The stock popup and progress windows of core/ui, on the sources the module links (tests/c/window_life.c) over a fake of the firmware that records the calls core/ui makes. What the tests
//! prove is what our code decides: the pool slots and handles, the order of open, close, unload, full table and refused push, that our close calls the firmware close at most once per
//! window and never a destructor, that the use count we hold is released exactly once and that the strings we make are destroyed, and the range the bar is given. The firmware's destructor and
//! the heap are not modelled here: the ui-demo device test reads the free heap before and after (docs/design/design-system.md section 12, rule 6: no harness constructs firmware views).
use dkui_host::session;
use std::ffi::{c_char, c_int, CStr, CString};

extern "C" {
    fn wl_reset();
    fn wl_sweep();
    fn wl_fw_close(i: c_int);
    fn wl_blocks() -> c_int;
    fn wl_str_made() -> c_int;
    fn wl_str_freed() -> c_int;
    fn wl_released(i: c_int) -> c_int;
    fn wl_flagged(i: c_int) -> c_int;
    fn wl_slots_in_use() -> c_int;
    fn wl_closes() -> c_int;
    fn wl_on_stack() -> c_int;
    fn wl_kind(i: c_int) -> c_int;
    fn wl_detach_added(i: c_int) -> c_int;
    fn wl_sets(i: c_int) -> c_int;
    fn wl_value(i: c_int) -> c_int;
    fn wl_max(i: c_int) -> c_int;
    fn wl_fail_push(on: c_int);
    fn wl_title(i: c_int) -> *const c_char;
    fn wl_popup_text(i: c_int) -> *const c_char;
    fn wl_log(i: c_int) -> *const c_char;
    fn wl_log_len() -> c_int;
    fn wl_popup_open(owner: usize, text: *const c_char) -> usize;
    fn wl_popup_close(h: usize);
    fn wl_progress_open(owner: usize, title: *const c_char) -> usize;
    fn wl_progress_set(h: usize, v: i32, m: i32);
    fn wl_progress_close(h: usize);
    fn wl_unload(owner: usize);
}

const OWNER: usize = 3;
const OTHER: usize = 4;
const WINDOWS: usize = 4;

fn text(p: *const c_char) -> String {
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn popup(owner: usize, s: &str) -> usize {
    let c = CString::new(s).unwrap();
    unsafe { wl_popup_open(owner, c.as_ptr()) }
}

fn progress(owner: usize, s: &str) -> usize {
    let c = CString::new(s).unwrap();
    unsafe { wl_progress_open(owner, c.as_ptr()) }
}

fn log() -> Vec<String> {
    (0..unsafe { wl_log_len() })
        .map(|i| text(unsafe { wl_log(i) }))
        .collect()
}

/// Nothing of ours is left: every string made was destroyed, every block's use count that we hold was released once, no slot is taken and no window is on the stack.
fn assert_clean() {
    unsafe {
        assert_eq!(
            wl_str_made(),
            wl_str_freed(),
            "every std::string made was destroyed"
        );
        for i in 0..wl_blocks() {
            assert_eq!(wl_released(i), 1, "block {i}: our use count released once");
        }
        assert_eq!(wl_slots_in_use(), 0, "every slot is free");
        assert_eq!(wl_on_stack(), 0, "no window is on the view stack");
    }
}

#[test]
fn a_popup_is_built_pushed_flagged_by_our_close_and_freed_in_our_pool_by_the_sweep() {
    let _g = session();
    unsafe {
        wl_reset();
        let h = popup(OWNER, "SAVED");
        assert_ne!(h, 0);
        assert_eq!(wl_kind(0), 1, "the stock popup constructor ran");
        assert_eq!(text(wl_popup_text(0)), "SAVED");
        // the string the constructor copied is ours to destroy at once; the detach callback is registered before the push; our own use is released after it
        assert_eq!(
            log(),
            [
                "mem_new",
                "str_ctor",
                "popup_ctor",
                "str_dtor",
                "detach_add",
                "push",
                "release"
            ]
        );
        assert_eq!(wl_on_stack(), 1);
        assert_eq!(wl_released(0), 1, "our use count was released once");
        wl_popup_close(h);
        assert_eq!(wl_closes(), 1);
        assert_eq!(wl_flagged(0), 1);
        assert_eq!(
            wl_on_stack(),
            1,
            "close only flags: the sweep removes the window"
        );
        wl_popup_close(h);
        assert_eq!(wl_closes(), 1, "a second close finds the window flagged");
        wl_sweep();
        assert_clean();
        wl_popup_close(h);
        assert_eq!(wl_closes(), 1, "a handle whose window is gone does nothing");
        assert_ne!(popup(OWNER, "AGAIN"), h, "a handle is not reused");
    }
}

#[test]
fn a_close_after_the_firmware_flagged_the_popup_is_the_same_flag_not_a_second_removal() {
    let _g = session();
    unsafe {
        wl_reset();
        let h = popup(OWNER, "FLAGGED");
        wl_fw_close(0); // the countdown ended or NO was pressed: flagged, not yet swept
        wl_popup_close(h);
        assert_eq!(
            wl_closes(),
            1,
            "slot 10 only sets the flag: calling it on a flagged window changes nothing"
        );
        assert_eq!(wl_flagged(0), 1);
        assert_eq!(wl_on_stack(), 1, "the sweep, not our close, removes it");
        wl_popup_close(h);
        assert_eq!(wl_closes(), 1, "our pool knows the close was asked");
        wl_sweep();
        assert_clean();

        let g = progress(OWNER, "UNLOADED");
        wl_fw_close(1);
        wl_unload(OWNER);
        assert_eq!(wl_closes(), 2, "an unload closes the flagged window once");
        wl_progress_close(g);
        wl_sweep();
        assert_clean();
    }
}

#[test]
fn a_popup_that_closes_itself_frees_its_handle_and_its_close_does_nothing() {
    let _g = session();
    unsafe {
        wl_reset();
        let h = popup(OWNER, "TIMEOUT");
        wl_fw_close(0); // the firmware's countdown (or NO) flagged it
        wl_sweep();
        assert_clean();
        let calls = wl_log_len();
        wl_popup_close(h);
        wl_unload(OWNER);
        assert_eq!(wl_closes(), 0, "we never called close");
        assert_eq!(
            wl_log_len(),
            calls,
            "after the detach notice the handle is stale: no firmware call of any kind on that view"
        );
        for _ in 0..WINDOWS {
            assert_ne!(popup(OWNER, "FREE SLOT"), 0, "the slot came back");
            wl_sweep();
        }
    }
}

#[test]
fn a_progress_keeps_its_title_and_takes_the_bar_until_it_closes() {
    let _g = session();
    unsafe {
        wl_reset();
        let h = progress(OWNER, "A TITLE THAT IS MUCH TOO LONG FOR THE BOX");
        assert_ne!(h, 0);
        assert_eq!(wl_kind(0), 2);
        assert_eq!(
            text(wl_title(0)),
            "A TITLE THAT IS MUCH TO",
            "cut to 23 characters"
        );
        assert_eq!(
            log(),
            ["mem_new", "progress_ctor", "detach_add", "push", "release"]
        );
        assert_eq!(
            wl_str_made(),
            0,
            "the firmware's constructor takes the C string itself"
        );
        wl_progress_set(h, 3, 10);
        assert_eq!((wl_value(0), wl_max(0)), (3, 10));
        wl_progress_close(h);
        wl_progress_set(h, 9, 10);
        assert_eq!(wl_sets(0), 1, "a closing window takes no more values");
        wl_sweep();
        assert_clean();
        wl_progress_set(h, 9, 10);
        assert_eq!(wl_sets(0), 1);
        wl_progress_close(h);
        assert_eq!(wl_closes(), 1);
    }
}

#[test]
fn a_handle_closes_only_what_it_opened() {
    let _g = session();
    unsafe {
        wl_reset();
        let p = popup(OWNER, "POPUP");
        let g = progress(OWNER, "PROGRESS");
        wl_progress_close(p);
        wl_popup_close(g);
        wl_progress_set(p, 1, 2);
        assert_eq!(
            wl_closes(),
            0,
            "a popup handle is no progress handle and the other way round"
        );
        assert_eq!(wl_sets(1), 0);
        wl_popup_close(p);
        wl_progress_close(g);
        wl_sweep();
        assert_clean();
    }
}

#[test]
fn an_unload_closes_its_windows_and_the_sweep_frees_their_handles() {
    let _g = session();
    unsafe {
        wl_reset();
        let mine_a = popup(OWNER, "MINE A");
        let mine_b = progress(OWNER, "MINE B");
        let theirs = progress(OTHER, "THEIRS");
        wl_unload(OWNER);
        assert_eq!(
            wl_closes(),
            2,
            "its two windows were closed, the other owner's was not"
        );
        assert_eq!(wl_on_stack(), 3, "the close only flags");
        wl_sweep();
        assert_eq!(wl_on_stack(), 1, "the other owner's window stays");
        wl_progress_set(mine_b, 1, 2);
        wl_popup_close(mine_a);
        assert_eq!(wl_sets(1), 0, "the unloaded owner's handles do nothing");
        wl_progress_close(theirs);
        wl_sweep();
        assert_clean();
        wl_unload(OWNER);
        assert_eq!(wl_closes(), 3, "a second unload finds nothing to close");
    }
}

#[test]
fn a_window_that_is_being_closed_is_not_closed_again_by_an_unload() {
    let _g = session();
    unsafe {
        wl_reset();
        let h = progress(OWNER, "CLOSING");
        wl_progress_close(h);
        wl_unload(OWNER);
        assert_eq!(wl_closes(), 1);
        wl_sweep();
        assert_clean();
    }
}

#[test]
fn a_full_table_refuses_the_next_window_and_builds_nothing_for_it() {
    let _g = session();
    unsafe {
        wl_reset();
        for i in 0..WINDOWS {
            assert_ne!(progress(OWNER, &format!("W{i}")), 0);
        }
        let blocks = wl_blocks();
        assert_eq!(popup(OWNER, "ONE TOO MANY"), 0);
        assert_eq!(progress(OWNER, "ONE TOO MANY"), 0);
        assert_eq!(wl_blocks(), blocks, "nothing was built for it");
        wl_unload(OWNER);
        wl_sweep();
        assert_clean();
        assert_ne!(popup(OWNER, "ROOM AGAIN"), 0);
    }
}

#[test]
fn a_refused_push_frees_the_handle_and_releases_our_use_count_once() {
    let _g = session();
    unsafe {
        wl_reset();
        wl_fail_push(1);
        assert_eq!(popup(OWNER, "REFUSED"), 0);
        assert_eq!(progress(OWNER, "REFUSED"), 0);
        assert_eq!(
            (wl_released(0), wl_released(1)),
            (1, 1),
            "our release is the only use of a block the manager refused"
        );
        assert_eq!(wl_on_stack(), 0);
        assert_eq!(wl_slots_in_use(), 0);
        assert_eq!(wl_str_made(), wl_str_freed());
        assert_eq!(wl_detach_added(0), 1);
        wl_fail_push(0);
        for _ in 0..WINDOWS {
            assert_ne!(
                popup(OWNER, "SLOT"),
                0,
                "the refused ones left no slot taken"
            );
        }
    }
}

#[test]
fn the_bar_gets_a_range_inside_the_window_and_free_of_32_bit_overflow() {
    let _g = session();
    unsafe {
        wl_reset();
        let h = progress(OWNER, "BAR");
        let cases: [(i32, i32, (i32, i32)); 7] = [
            (3, 10, (3, 10)),
            (-5, 10, (0, 10)),  // a negative value is an empty bar
            (15, 10, (10, 10)), // above the range is a full bar
            (5, 0, (0, 1)),     // no range: an empty bar
            (5, -3, (0, 1)),
            (i32::MAX, i32::MAX, (0xfffff, 0xfffff)), // the whole range, scaled to fit
            (i32::MAX / 2, i32::MAX, (0x7ffff, 0xfffff)),
        ];
        for (n, (value, max, want)) in cases.into_iter().enumerate() {
            wl_progress_set(h, value, max);
            assert_eq!((wl_value(0), wl_max(0)), want, "set({value}, {max})");
            assert_eq!(wl_sets(0), n as i32 + 1);
            // the firmware multiplies by the bar width in 32 bits: the product of the largest bar (0x7ff pixels) must fit
            assert!(i64::from(wl_value(0)) * 0x7ff <= i64::from(i32::MAX));
        }
        wl_progress_close(h);
        wl_sweep();
        assert_clean();
    }
}
