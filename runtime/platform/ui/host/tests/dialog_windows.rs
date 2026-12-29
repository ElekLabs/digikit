//! A confirm and a choice asked while a dialog is open, through the calls a module makes (src/dialog_windows.c).
use dkui_host::session;
use std::ffi::c_int;

extern "C" {
    fn dw_reset(holder: usize, asker: usize);
    fn dw_confirm(asker: usize) -> i32;
    fn dw_choice(asker: usize) -> i32;
    fn dw_pass();
    fn dw_opened() -> c_int;
    fn dw_confirms() -> c_int;
    fn dw_choices() -> c_int;
    fn dw_confirm_answer() -> i32;
    fn dw_confirm_source() -> u32;
    fn lg_reset();
    fn lg_count() -> i32;
    fn rt_set_source(s: u32);
}

const HOLDER: usize = 2;
const ASKER: usize = 5;
/// `DK_E_BUSY` of <dk/core/status.h>.
const E_BUSY: i32 = -12;

#[test]
fn a_busy_confirm_is_answered_no_on_the_next_pass_once_as_its_owner() {
    let _g = session();
    unsafe {
        dw_reset(HOLDER, ASKER);
        rt_set_source(0);
        assert_eq!(dw_confirm(ASKER), 0);
        assert_eq!((dw_confirms(), dw_opened()), (0, 0), "nothing yet");
        dw_pass();
        assert_eq!(
            (dw_confirms(), dw_confirm_answer(), dw_confirm_source()),
            (1, 0, ASKER as u32)
        );
        dw_pass();
        assert_eq!((dw_confirms(), dw_opened()), (1, 0));
    }
}

#[test]
fn a_busy_choice_is_refused_without_an_answer_and_logged_once() {
    let _g = session();
    unsafe {
        dw_reset(HOLDER, ASKER);
        lg_reset();
        assert_eq!(dw_choice(ASKER), E_BUSY);
        assert_eq!(dw_choice(ASKER), E_BUSY);
        dw_pass();
        assert_eq!((dw_choices(), dw_opened(), lg_count()), (0, 0, 1));
    }
}
