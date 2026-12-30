//! The questions that could not be shown: a confirm asked while a dialog is open is answered "no" on the next UI pass, once, as its owner, and not at all when its owner unloads first.
use dkui_host::session;
use std::ffi::c_int;

extern "C" {
    fn aq_reset();
    fn aq_put(owner: usize, tag: c_int, answer: i32) -> i32;
    fn aq_put_no_done() -> i32;
    fn aq_ask_again();
    fn aq_run() -> u32;
    fn aq_drop(owner: usize) -> u32;
    fn aq_pending() -> u32;
    fn aq_calls(tag: c_int) -> c_int;
    fn aq_answer(tag: c_int) -> i32;
    fn aq_seen(tag: c_int) -> u32;
    fn rt_set_source(s: u32);
    fn rt_source() -> u32;
}

#[test]
fn a_queued_answer_is_given_once_on_the_next_pass_as_its_owner() {
    let _g = session();
    unsafe {
        aq_reset();
        rt_set_source(2);
        assert_eq!(aq_put(4, 0, 0), 0); // the owner key 4: source 4
        assert_eq!(
            (aq_calls(0), aq_pending()),
            (0, 1),
            "nothing before the pass"
        );
        assert_eq!(aq_run(), 1);
        assert_eq!((aq_calls(0), aq_answer(0), aq_seen(0)), (1, 0, 4));
        assert_eq!(rt_source(), 2, "the earlier source is back");
        assert_eq!((aq_run(), aq_calls(0)), (0, 1), "the next pass has none");
        rt_set_source(0);
    }
}

#[test]
fn an_owner_that_unloads_before_the_pass_gets_no_answer() {
    let _g = session();
    unsafe {
        aq_reset();
        aq_put(4, 0, 0);
        aq_put(5, 1, 0);
        assert_eq!(aq_drop(4), 1);
        assert_eq!(aq_run(), 1);
        assert_eq!(
            (aq_calls(0), aq_calls(1)),
            (0, 1),
            "only the other owner is answered"
        );
    }
}

#[test]
fn a_question_asked_from_an_answer_waits_for_the_pass_after() {
    let _g = session();
    unsafe {
        aq_reset();
        aq_put(4, 0, 0);
        aq_ask_again();
        assert_eq!(aq_run(), 1);
        assert_eq!(aq_calls(1), 0, "not in the same pass");
        assert_eq!(aq_run(), 1);
        assert_eq!(aq_calls(1), 1);
    }
}

#[test]
fn a_full_table_and_a_missing_callback_keep_nothing() {
    let _g = session();
    unsafe {
        aq_reset();
        assert_eq!(aq_put_no_done(), -1);
        for i in 0..4 {
            assert_eq!(aq_put(1, i, 0), 0);
        }
        assert_eq!(aq_put(1, 0, 0), -1, "no room: the call fails as it did");
        assert_eq!(aq_pending(), 4);
    }
}
