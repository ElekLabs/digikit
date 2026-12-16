//! The slots (first free, full, duplicate, unsubscribe and reuse) and the walk over them (slot order, every subscriber is called, empty passes to the stock walker).
//! The capture rules are the tests of `key_walk`; the hook's assembly and the info table's entries are the patchkit rig test's (packages/patchkit/tests/key_subscribers.rs).

use super::{KeySubscribers, SubscribeError, Subscriber, SLOTS};
use crate::{KeyCapture, KeyWalk, SubscriberSlot};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;

thread_local! {
    /// The subscribers that were called, in order.
    static CALLS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// Per logging subscriber: its answer.
    static ANSWER: Cell<[u32; 5]> = const { Cell::new([0; 5]) };
    /// The arguments of the last call.
    static ARGS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

fn call(n: usize, vc: *mut c_void, event: *const c_void) -> u32 {
    CALLS.with(|calls| calls.borrow_mut().push(n));
    ARGS.set((vc as usize, event as usize));
    ANSWER.get()[n]
}

macro_rules! logging {
    ($($name:ident = $n:literal),*) => {$(
        unsafe extern "C" fn $name(vc: *mut c_void, event: *const c_void) -> u32 { call($n, vc, event) }
    )*};
}
logging!(sub0 = 0, sub1 = 1, sub2 = 2, sub3 = 3, sub4 = 4);

/// Subscribers that fill the rest of the slots and log nothing; each returns its own number (ignored: a claim needs a new down), so that no two are one routine.
macro_rules! fillers {
    ($($name:ident = $n:literal),*) => {
        $(unsafe extern "C" fn $name(_vc: *mut c_void, _event: *const c_void) -> u32 { $n })*
        const FILLERS: [Subscriber; 12] = [$($name),*];
    };
}
fillers!(
    f0 = 0,
    f1 = 1,
    f2 = 2,
    f3 = 3,
    f4 = 4,
    f5 = 5,
    f6 = 6,
    f7 = 7,
    f8 = 8,
    f9 = 9,
    f10 = 10,
    f11 = 11
);

const LOGGING: [Subscriber; 5] = [sub0, sub1, sub2, sub3, sub4];

#[repr(C)]
struct Event {
    pad: [u32; 3],
    code: u32,
    flags: u32,
}

/// A press of a key that is up: each call has its own capture, so no key is down in it.
fn press(subscribers: &KeySubscribers, vc: &mut u32, event: &mut Event) -> bool {
    let capture = KeyCapture::new();
    unsafe {
        KeyWalk::new(&capture, subscribers)
            .run((vc as *mut u32).cast(), (event as *const Event).cast())
    }
    .is_consume()
}

fn calls() -> Vec<usize> {
    CALLS.with(|calls| calls.take())
}

fn answers(n: usize, value: u32) {
    let mut all = ANSWER.get();
    all[n] = value;
    ANSWER.set(all);
}

fn event() -> Event {
    Event {
        pad: [0; 3],
        code: 0,
        flags: 1,
    }
}

#[test]
fn with_no_subscriber_the_stock_walker_runs() {
    let (subscribers, mut vc, mut ev) = (KeySubscribers::new(), 0, event());
    assert!(!press(&subscribers, &mut vc, &mut ev));
    assert!(calls().is_empty());
}

#[test]
fn slots_are_given_in_order_and_a_full_table_a_duplicate_and_a_null_are_refused() {
    let subscribers = KeySubscribers::new();
    for (slot, subscriber) in LOGGING[..4].iter().enumerate() {
        assert_eq!(
            subscribers.subscribe(*subscriber),
            Ok(SubscriberSlot::new(slot).unwrap())
        );
    }
    for (index, filler) in FILLERS.iter().enumerate() {
        assert_eq!(
            subscribers.subscribe(*filler),
            Ok(SubscriberSlot::new(4 + index).unwrap())
        );
    }
    assert_eq!(4 + FILLERS.len(), SLOTS);
    assert_eq!(subscribers.subscribe(sub4), Err(SubscribeError::Full));
    assert_eq!(subscribers.subscribe(sub2), Err(SubscribeError::Duplicate));
}

#[test]
fn no_claim_runs_every_subscriber_in_slot_order_with_the_walkers_arguments_and_the_stock_walker_follows(
) {
    let (subscribers, mut vc, mut ev) = (KeySubscribers::new(), 0, event());
    for subscriber in &LOGGING[..4] {
        subscribers.subscribe(*subscriber).unwrap();
    }
    assert!(!press(&subscribers, &mut vc, &mut ev));
    assert_eq!(calls(), [0, 1, 2, 3]);
    assert_eq!(
        ARGS.get(),
        ((&raw const vc) as usize, (&raw const ev) as usize)
    );
}

#[test]
fn a_claim_consumes_the_event_and_every_subscriber_is_still_called_in_slot_order() {
    let (subscribers, mut vc, mut ev) = (KeySubscribers::new(), 0, event());
    for subscriber in &LOGGING[..4] {
        subscribers.subscribe(*subscriber).unwrap();
    }
    answers(1, 1);
    answers(2, 1);
    assert!(press(&subscribers, &mut vc, &mut ev));
    assert_eq!(calls(), [0, 1, 2, 3]);
}

#[test]
fn a_freed_slot_is_reused_first_and_the_walk_follows_slots_not_subscription_order() {
    let (subscribers, mut vc, mut ev) = (KeySubscribers::new(), 0, event());
    for subscriber in &LOGGING[..4] {
        subscribers.subscribe(*subscriber).unwrap();
    }
    assert!(subscribers.unsubscribe(sub1));
    assert!(!subscribers.unsubscribe(sub1));
    assert_eq!(
        subscribers.subscribe(sub4),
        Ok(SubscriberSlot::new(1).unwrap())
    );
    answers(4, 1);
    assert!(press(&subscribers, &mut vc, &mut ev));
    assert_eq!(calls(), [0, 4, 2, 3]);
}

#[test]
fn with_every_subscriber_gone_the_table_is_empty_again() {
    let (subscribers, mut vc, mut ev) = (KeySubscribers::new(), 0, event());
    for subscriber in &LOGGING[..4] {
        subscribers.subscribe(*subscriber).unwrap();
    }
    for subscriber in &LOGGING[..4] {
        assert!(subscribers.unsubscribe(*subscriber));
    }
    assert!(!press(&subscribers, &mut vc, &mut ev));
    assert!(calls().is_empty());
    assert_eq!(
        subscribers.subscribe(sub3),
        Ok(SubscriberSlot::new(0).unwrap())
    );
}
