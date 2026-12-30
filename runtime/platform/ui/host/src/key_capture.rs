//! core/input's KeyCapture for the C harness (tests/c/views.c): the fake firmware's key seams are these functions, over the real Rust owner (crate `dkrt-input-keys`, the rules of
//! docs/plans/shortcuts.md 8.5). The state is per thread, like the model of the fake; `hk_reset` starts a case with a new capture and no subscriber.

use dkrt_input_keys::{
    KeyCapture, KeyFlags, KeySubscribers, KeyWalk, PanelCode, Receiver, RouteFn, SlotSet,
    Subscriber, ViewCookie,
};
use std::cell::RefCell;
use std::ffi::c_void;

/// The capture and the subscribers of one case. Callbacks re-enter through shared borrows only: `hk_reset` is never called from one.
#[derive(Default)]
struct Rig {
    capture: KeyCapture,
    subscribers: KeySubscribers,
}

thread_local! {
    static RIG: RefCell<Rig> = RefCell::new(Rig::default());
}

fn rig<T>(f: impl FnOnce(&Rig) -> T) -> T {
    RIG.with(|rig| f(&rig.borrow()))
}

/// A new capture whose route is `route`, and no subscriber.
#[no_mangle]
pub extern "C" fn hk_reset(route: Option<RouteFn>) {
    RIG.with(|rig| {
        let fresh = Rig::default();
        fresh.capture.set_route(route);
        *rig.borrow_mut() = fresh;
    });
}

#[no_mangle]
pub extern "C" fn hk_new_down(code: u32) -> i32 {
    rig(|r| i32::from(r.capture.is_new_down(PanelCode::new(code))))
}

#[no_mangle]
pub extern "C" fn hk_claim(code: u32, cookie: u32) {
    rig(|r| {
        r.capture
            .claim_view(PanelCode::new(code), ViewCookie::from_raw(cookie))
    });
}

#[no_mangle]
pub extern "C" fn hk_unwind(cookie: u32, call: i32) {
    rig(|r| r.capture.unwind(ViewCookie::from_raw(cookie), call != 0));
}

/// One event through the capture alone (no subscriber is offered it): 1 when it is consumed.
#[no_mangle]
pub extern "C" fn hk_dispatch(code: u32, flags: u32) -> i32 {
    rig(|r| {
        r.capture.begin(PanelCode::new(code), KeyFlags::new(flags));
        i32::from(
            r.capture
                .dispatch(KeyFlags::new(flags), SlotSet::empty())
                .is_consume(),
        )
    })
}

/// One event through the whole walk, subscribers first: 1 when it is consumed.
///
/// # Safety
/// `event` is a `KeyEvent`: readable words at +0xc and +0x10.
#[no_mangle]
pub unsafe extern "C" fn hk_walk(vc: *mut c_void, event: *const c_void) -> u32 {
    rig(|r| {
        u32::from(unsafe { KeyWalk::new(&r.capture, &r.subscribers).run(vc, event) }.is_consume())
    })
}

#[no_mangle]
pub extern "C" fn hk_subscribe(subscriber: Subscriber) -> i32 {
    rig(|r| {
        r.subscribers
            .subscribe(subscriber)
            .map_or(-1, |slot| slot.index() as i32)
    })
}

#[no_mangle]
pub extern "C" fn hk_unsubscribe(subscriber: Subscriber) -> i32 {
    rig(|r| i32::from(!r.subscribers.unsubscribe(subscriber)))
}

/// The receiver word of the key `code`: the published form (kind in the top byte), 0 while the key is up.
#[no_mangle]
pub extern "C" fn hk_receiver(code: u32) -> u32 {
    rig(|r| {
        r.capture
            .receiver(PanelCode::new(code))
            .map_or(0, Receiver::to_word)
    })
}

/// The counter `which` of the published table (the order of `Counters`).
#[no_mangle]
pub extern "C" fn hk_counter(which: usize) -> u32 {
    rig(|r| {
        assert!(which < dkrt_input_keys::Counters::WORDS);
        // SAFETY: the published table is `Counters::WORDS` words from here.
        unsafe { *KeyCapture::counter_words(&r.capture).add(which) }
    })
}
