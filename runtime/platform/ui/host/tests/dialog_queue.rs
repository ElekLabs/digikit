//! The waiting message of core/ui: it waits while a dialog is open, is due on the first free pass, is replaced by a newer one and times out.
use dkui_host::session;
use std::ffi::{c_char, c_int, CStr, CString};

extern "C" {
    fn dq_reset();
    fn dq_put(l1: *const c_char, l2: *const c_char);
    fn dq_pending() -> c_int;
    fn dq_pass(open: c_int) -> c_int;
    fn dq_take(out: *mut c_char, size: c_int) -> c_int;
}

fn put(l1: &str, l2: &str) {
    let (a, b) = (CString::new(l1).unwrap(), CString::new(l2).unwrap());
    unsafe { dq_put(a.as_ptr(), b.as_ptr()) }
}

fn take() -> Option<String> {
    let mut buf = [0 as c_char; 96];
    unsafe {
        if dq_take(buf.as_mut_ptr(), 96) == 0 {
            return None;
        }
        Some(CStr::from_ptr(buf.as_ptr()).to_str().unwrap().to_string())
    }
}

#[test]
fn a_message_waits_while_a_dialog_is_open_and_is_due_on_the_first_free_pass() {
    let _g = session();
    unsafe {
        dq_reset();
        assert_eq!(dq_pass(0), 0, "nothing waits");
        put("SAMPLE", "DOES NOT FIT");
        assert_eq!(dq_pass(1), 0);
        assert_eq!(dq_pass(1), 0);
        assert_eq!(dq_pending(), 1);
        assert_eq!(dq_pass(0), 1, "the dialog closed: due");
    }
    assert_eq!(take().as_deref(), Some("SAMPLE|DOES NOT FIT"));
    assert_eq!(take(), None, "taken once");
    assert_eq!(unsafe { dq_pending() }, 0);
}

#[test]
fn a_newer_message_replaces_the_waiting_one_and_long_lines_are_cut() {
    let _g = session();
    unsafe { dq_reset() };
    put("FIRST", "ONE");
    put("SECOND", &"X".repeat(60));
    assert_eq!(unsafe { dq_pass(0) }, 1);
    assert_eq!(take(), Some(format!("SECOND|{}", "X".repeat(32))));
}

#[test]
fn a_message_that_waits_too_long_is_dropped() {
    let _g = session();
    unsafe { dq_reset() };
    put("A", "B");
    for _ in 0..2999 {
        assert_eq!(unsafe { dq_pass(1) }, 0);
    }
    assert_eq!(unsafe { dq_pending() }, 1);
    assert_eq!(unsafe { dq_pass(1) }, 0);
    assert_eq!(unsafe { dq_pending() }, 0, "3000 busy passes: dropped");
    assert_eq!(unsafe { dq_pass(0) }, 0);
}
