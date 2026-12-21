//! The refusals that core/ui tells: a call that opens something and is refused is logged (UI_OPEN_REFUSED) once for each owner and call, until the owner unloads.
use dkui_host::session;

extern "C" {
    fn refuse(owner: usize, what: u32, reason: i32) -> i32;
    fn refusal_unload(owner: usize);
    fn lg_reset();
    fn lg_count() -> i32;
    fn lg_word(i: i32, w: i32) -> u32;
}

use dkrt_sdk::logk::{F_KEEP, UI_OPEN_REFUSED};

// the calls of its `what` (src/refusals.h)
const VIEW: u32 = 1;
const CONFIRM: u32 = 2;
const TEXT: u32 = 4;
const BUSY: i32 = -12;

fn logged() -> i32 {
    unsafe { lg_count() }
}

#[test]
fn a_refusal_is_logged_once_for_each_owner_and_call_and_gives_its_reason_back() {
    let _g = session();
    unsafe {
        refusal_unload(3);
        refusal_unload(4);
        lg_reset();
        assert_eq!(
            refuse(3, CONFIRM, BUSY),
            BUSY,
            "the reason is the return value"
        );
        assert_eq!(
            (
                lg_word(0, 0),
                lg_word(0, 1),
                lg_word(0, 2),
                lg_word(0, 3),
                lg_word(0, 4)
            ),
            (
                u32::from(UI_OPEN_REFUSED),
                u32::from(F_KEEP),
                3,
                CONFIRM,
                BUSY as u32
            ),
            "kind, flags, owner, call, reason"
        );
        for _ in 0..5 {
            refuse(3, CONFIRM, BUSY);
        }
        assert_eq!(logged(), 1, "the same owner and call again says nothing");
        refuse(3, TEXT, BUSY);
        refuse(4, CONFIRM, BUSY);
        assert_eq!(logged(), 3, "another call, another owner");
        refusal_unload(3);
        refuse(3, CONFIRM, BUSY);
        refuse(3, VIEW, 0);
        assert_eq!(
            logged(),
            5,
            "an owner that unloaded and loads again is told again"
        );
        refuse(0, CONFIRM, BUSY);
        assert_eq!(logged(), 5, "no owner, no line");
        refusal_unload(3);
        refusal_unload(4);
    }
}
