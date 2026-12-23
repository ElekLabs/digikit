//! KeyCapture and the key walk over scripted key events, fake subscribers and a fake route function: the rules of docs/plans/shortcuts.md 8.5. No firmware.

use super::KeyWalk;
use crate::{
    KeyCapture, KeyFlags, KeySubscribers, PanelCode, Receiver, Subscriber, SubscriberSlot,
    ViewCookie,
};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;

/// A `KeyEvent` as the walker reads it: the code at +0xc, the flags at +0x10.
#[repr(C)]
struct Event {
    pad: [u32; 3],
    code: u32,
    flags: u32,
}

const DOWN: u32 = 0x01;
/// A repeat: the press bit and the repeat bit (3).
const REPEAT: u32 = 0x09;
/// A release: bit 0 clear.
const UP: u32 = 0x10;
const SYNTHETIC: u32 = 0x8000_0000;
const NO_KEY: u32 = 0xffff;

thread_local! {
    /// Per subscriber: the (flags << 8 | code) of each event it saw.
    static SEEN: RefCell<[Vec<u32>; 2]> = const { RefCell::new([Vec::new(), Vec::new()]) };
    /// Per subscriber: the key it answers 1 for (any event of it).
    static CLAIMS: Cell<[u32; 2]> = const { Cell::new([NO_KEY; 2]) };
    /// The route function of core/ui logs (cookie, code, flags).
    static ROUTED: RefCell<Vec<(u32, u32, u32)>> = const { RefCell::new(Vec::new()) };
}

fn answer(subscriber: usize, event: *const c_void) -> u32 {
    let event = unsafe { &*event.cast::<Event>() };
    SEEN.with(|seen| seen.borrow_mut()[subscriber].push(event.flags << 8 | event.code));
    u32::from(event.code == CLAIMS.get()[subscriber])
}

unsafe extern "C" fn sub0(_vc: *mut c_void, event: *const c_void) -> u32 {
    answer(0, event)
}

unsafe extern "C" fn sub1(_vc: *mut c_void, event: *const c_void) -> u32 {
    answer(1, event)
}

unsafe extern "C" fn route(cookie: u32, code: u32, flags: u32) -> i32 {
    ROUTED.with(|routed| routed.borrow_mut().push((cookie, code, flags)));
    1
}

fn claims(subscriber: usize, key: u32) {
    let mut all = CLAIMS.get();
    all[subscriber] = key;
    CLAIMS.set(all);
}

fn seen(subscriber: usize) -> usize {
    SEEN.with(|seen| seen.borrow()[subscriber].len())
}

fn routed() -> Vec<(u32, u32, u32)> {
    ROUTED.with(|routed| routed.borrow().clone())
}

/// The capture and the subscribers of one case, each case on a thread of its own.
struct Rig {
    capture: KeyCapture,
    subscribers: KeySubscribers,
}

impl Rig {
    fn new() -> Self {
        let rig = Self {
            capture: KeyCapture::new(),
            subscribers: KeySubscribers::new(),
        };
        rig.capture.set_route(Some(route));
        rig
    }

    fn subscribe(&self, subscriber: Subscriber) -> SubscriberSlot {
        self.subscribers.subscribe(subscriber).unwrap()
    }

    /// One event through the walk: whether it is consumed.
    fn walk(&self, code: u32, flags: u32) -> bool {
        let event = Event {
            pad: [0; 3],
            code,
            flags,
        };
        let walk = KeyWalk::new(&self.capture, &self.subscribers);
        unsafe { walk.run(std::ptr::null_mut(), (&raw const event).cast()) }.is_consume()
    }

    fn entry(&self, code: u32) -> Option<Receiver> {
        self.capture.receiver(PanelCode::new(code))
    }

    fn is_new_down(&self, code: u32) -> bool {
        self.capture.is_new_down(PanelCode::new(code))
    }

    fn claim_view(&self, code: u32, cookie: u32) {
        self.capture
            .claim_view(PanelCode::new(code), ViewCookie::from_raw(cookie));
    }

    fn unwind(&self, cookie: u32, call: bool) {
        self.capture.unwind(ViewCookie::from_raw(cookie), call);
    }
}

fn view(cookie: u32) -> Option<Receiver> {
    Some(Receiver::View(ViewCookie::from_raw(cookie)))
}

fn subscriber(slot: usize) -> Option<Receiver> {
    Some(Receiver::Subscriber(SubscriberSlot::new(slot).unwrap()))
}

const FIRMWARE: Option<Receiver> = Some(Receiver::Firmware);
const ORPHAN: Option<Receiver> = Some(Receiver::Orphan);

#[test]
fn a_key_nobody_claims_goes_to_the_stock_walker_and_is_clear_after_its_up() {
    let rig = Rig::new();
    assert!(!rig.walk(5, DOWN));
    assert_eq!(rig.entry(5), FIRMWARE);
    assert!(!rig.walk(5, UP));
    assert_eq!(rig.entry(5), None);
}

#[test]
fn a_press_with_the_repeat_flag_is_not_a_new_down_and_keeps_the_entry() {
    let rig = Rig::new();
    rig.walk(5, DOWN);
    assert!(!rig.walk(5, REPEAT));
    assert!(!rig.is_new_down(5));
    assert_eq!(rig.entry(5), FIRMWARE);
    assert_eq!(rig.capture.counters().stale(), 0);
}

#[test]
fn a_repeat_whose_down_was_skipped_passes_and_records_nothing() {
    let rig = Rig::new();
    assert!(!rig.walk(6, REPEAT));
    assert!(rig.entry(6).is_none() && !rig.is_new_down(6));
}

#[test]
fn an_up_with_no_entry_passes() {
    let rig = Rig::new();
    assert!(!rig.walk(9, UP));
    assert_eq!(rig.entry(9), None);
}

#[test]
fn a_view_that_takes_a_new_down_receives_its_repeat_and_up_through_route() {
    let rig = Rig::new();
    rig.walk(7, DOWN);
    assert!(rig.is_new_down(7));
    rig.claim_view(7, 0x0102);
    assert_eq!(rig.entry(7), view(0x0102));
    assert!(!rig.is_new_down(7));
    assert!(rig.walk(7, REPEAT));
    assert_eq!(rig.entry(7), view(0x0102));
    assert!(rig.walk(7, UP));
    assert_eq!(rig.entry(7), None);
    assert_eq!(routed(), [(0x0102, 7, REPEAT), (0x0102, 7, UP)]);
}

#[test]
fn a_claim_of_another_key_or_after_the_walk_moved_on_changes_nothing() {
    let rig = Rig::new();
    rig.walk(7, DOWN);
    rig.claim_view(8, 1);
    assert!(rig.entry(8).is_none() && rig.entry(7) == FIRMWARE);
    rig.walk(7, UP);
    rig.claim_view(7, 1);
    assert_eq!(rig.entry(7), None);
}

#[test]
fn every_subscriber_sees_every_event_and_the_first_claimant_owns_the_key() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    rig.subscribe(sub1);
    claims(0, 3);
    claims(1, 3);
    assert!(rig.walk(3, DOWN));
    assert_eq!(rig.entry(3), subscriber(0));
    assert!(seen(0) == 1 && seen(1) == 1);
    assert!(rig.walk(3, REPEAT));
    // the up is consumed whatever the subscriber returns
    claims(0, NO_KEY);
    claims(1, NO_KEY);
    assert!(rig.walk(3, UP));
    assert!(seen(0) == 3 && seen(1) == 3);
    assert!(rig.entry(3).is_none() && routed().is_empty());
}

#[test]
fn the_up_of_a_claimed_key_is_consumed_and_a_second_up_passes() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 4);
    assert!(rig.walk(4, DOWN));
    assert!(rig.walk(4, UP));
    assert!(!rig.walk(4, UP));
}

#[test]
fn the_ups_of_a_hold_and_a_claimed_trigger_follow_their_own_entries_in_every_release_order() {
    const ORDERS: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    const KEYS: [u32; 3] = [16, 17, 20];
    for order in ORDERS {
        let rig = Rig::new();
        rig.subscribe(sub0);
        claims(0, KEYS[2]);
        assert!(!rig.walk(KEYS[0], DOWN));
        assert!(!rig.walk(KEYS[1], DOWN));
        assert!(rig.walk(KEYS[2], DOWN));
        assert!(rig.entry(KEYS[0]) == FIRMWARE && rig.entry(KEYS[1]) == FIRMWARE);
        assert_eq!(rig.entry(KEYS[2]), subscriber(0));
        for index in order {
            let key = KEYS[index];
            assert_eq!(rig.walk(key, UP), key == KEYS[2]);
            assert_eq!(rig.entry(key), None);
        }
    }
}

#[test]
fn an_up_follows_its_own_entry_when_another_key_went_down_after_it() {
    // A down, B down, A up: no bitmap anywhere, A's up still reaches A's receiver and B's entry stays
    let rig = Rig::new();
    rig.walk(10, DOWN);
    rig.claim_view(10, 0x0201);
    rig.walk(11, DOWN);
    assert!(rig.walk(10, UP));
    assert!(rig.entry(10).is_none() && rig.entry(11) == FIRMWARE);
    assert_eq!(routed().len(), 1);
    assert_eq!(routed()[0].1, 10);
}

#[test]
fn an_up_goes_to_the_view_that_took_its_down_not_to_the_view_that_took_another_key() {
    let rig = Rig::new();
    rig.walk(50, DOWN);
    rig.claim_view(50, 0x0101);
    rig.walk(51, DOWN);
    rig.claim_view(51, 0x0202);
    assert!(rig.walk(50, UP));
    assert_eq!(routed()[0].0, 0x0101);
    assert!(rig.walk(51, UP));
    assert_eq!(routed()[1].0, 0x0202);
}

#[test]
fn a_closing_view_gets_a_synthetic_up_for_each_key_it_holds_and_the_real_up_is_consumed_once() {
    let rig = Rig::new();
    rig.walk(12, DOWN);
    rig.claim_view(12, 0x0301);
    rig.walk(13, DOWN);
    rig.claim_view(13, 0x0302);
    rig.unwind(0x0301, true);
    assert_eq!(routed(), [(0x0301, 12, SYNTHETIC)]);
    assert!(rig.entry(12) == ORPHAN && rig.entry(13) == view(0x0302));
    assert!(rig.walk(12, UP));
    assert_eq!(rig.entry(12), None);
    assert_eq!(rig.capture.counters().orphan(), 1);
    assert_eq!(routed().len(), 1);
}

#[test]
fn an_unload_orphans_the_keys_of_a_view_without_calling_it() {
    let rig = Rig::new();
    rig.walk(14, DOWN);
    rig.claim_view(14, 0x0401);
    rig.unwind(0x0401, false);
    assert!(routed().is_empty() && rig.entry(14) == ORPHAN);
    assert!(rig.walk(14, REPEAT));
    assert!(rig.walk(14, UP) && rig.entry(14).is_none());
}

#[test]
fn a_subscriber_that_went_away_with_the_key_down_has_its_up_consumed_and_counted() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 15);
    assert!(rig.walk(15, DOWN));
    assert!(rig.subscribers.unsubscribe(sub0));
    assert!(rig.walk(15, UP));
    assert!(rig.entry(15).is_none() && rig.capture.counters().orphan() == 1);
}

#[test]
fn a_subscriber_put_in_the_slot_of_the_one_that_left_receives_its_up_uncounted() {
    // the limit of 8.5a: the table is written by the platform table too, so a slot has no generation; the entry names the slot, and the new subscriber (which sees every event anyway) is
    // the receiver. The up is consumed (the stock walker never saw the down) and is not counted as an orphan.
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 15);
    rig.walk(15, DOWN);
    rig.subscribers.unsubscribe(sub0);
    rig.subscribe(sub1);
    assert!(rig.walk(15, UP));
    assert_eq!(seen(1), 1);
    assert!(rig.entry(15).is_none() && rig.capture.counters().orphan() == 0);
}

#[test]
fn a_key_index_of_64_or_more_passes_untracked_and_is_counted() {
    let rig = Rig::new();
    assert!(!rig.walk(64, DOWN) && !rig.walk(64, UP));
    assert!(!rig.walk(200, DOWN));
    assert_eq!(rig.capture.counters().range(), 3);
    assert!(!rig.is_new_down(64));
}

#[test]
fn trig_keys_at_firmware_index_24_to_39_record_and_release_like_any_key() {
    let rig = Rig::new();
    assert!(!rig.walk(24, DOWN) && rig.entry(24) == FIRMWARE);
    assert!(!rig.walk(24, UP) && rig.entry(24).is_none());
    assert!(!rig.walk(39, DOWN) && rig.entry(39) == FIRMWARE);
    assert!(!rig.walk(39, UP) && rig.entry(39).is_none());
}

#[test]
fn a_routed_key_with_no_route_function_is_consumed_as_an_orphan() {
    let rig = Rig::new();
    rig.capture.set_route(None);
    rig.walk(20, DOWN);
    rig.claim_view(20, 5);
    assert!(rig.walk(20, UP) && rig.capture.counters().orphan() == 1);
}

#[test]
fn the_trigger_of_a_chord_is_consumed_and_the_hold_released_first_goes_to_the_firmware() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 21);
    rig.walk(20, DOWN);
    assert!(rig.walk(21, DOWN));
    // holding the trigger while the hold is down: no second claim, still its own
    assert!(rig.walk(21, REPEAT));
    assert!(!rig.walk(20, UP));
    assert_eq!(rig.entry(21), subscriber(0));
    assert!(rig.walk(21, UP));
    assert!(rig.entry(20).is_none() && rig.entry(21).is_none());
    // the subscriber saw the hold's events too: its held state stays true
    assert!(seen(0) >= 3);
}

#[test]
fn the_trigger_released_first_leaves_the_hold_with_the_firmware() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 21);
    rig.walk(20, DOWN);
    rig.walk(21, DOWN);
    assert!(rig.walk(21, UP));
    assert_eq!(rig.entry(20), FIRMWARE);
    assert!(!rig.walk(20, UP));
    assert!(rig.entry(20).is_none() && rig.entry(21).is_none());
}

#[test]
fn a_trigger_pressed_again_while_the_hold_stays_down_is_a_new_claim() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 21);
    rig.walk(20, DOWN);
    assert!(rig.walk(21, DOWN) && rig.walk(21, UP));
    assert!(rig.walk(21, DOWN) && rig.entry(21) == subscriber(0));
    assert_eq!(rig.capture.counters().claimed_subscriber(), 2);
    assert!(rig.walk(21, UP) && !rig.walk(20, UP));
}

#[test]
fn a_skipped_down_leaves_no_entry_and_its_up_passes() {
    let rig = Rig::new();
    assert!(!rig.walk(30, UP) && rig.entry(30).is_none());
}

#[test]
fn a_new_down_over_the_entry_of_a_skipped_up_replaces_it_and_is_counted_stale() {
    // the release of 31 never reached the walk: the next press is a new down because of its flags, not a repeat of the old entry
    let rig = Rig::new();
    rig.walk(31, DOWN);
    assert!(!rig.walk(31, DOWN));
    assert!(rig.is_new_down(31));
    assert_eq!(rig.capture.counters().stale(), 1);
    assert_eq!(rig.entry(31), FIRMWARE);
    assert!(!rig.walk(31, UP) && rig.entry(31).is_none());
}

#[test]
fn a_new_down_over_a_stale_routed_entry_goes_to_the_stock_walker_and_a_view_may_take_it() {
    let rig = Rig::new();
    rig.walk(32, DOWN);
    // its up is skipped
    rig.claim_view(32, 0x0505);
    assert!(!rig.walk(32, DOWN));
    assert!(routed().is_empty() && rig.capture.counters().stale() == 1);
    assert!(rig.is_new_down(32));
    rig.claim_view(32, 0x0606);
    assert_eq!(rig.entry(32), view(0x0606));
    assert!(rig.walk(32, UP));
    assert!(routed()[0].0 == 0x0606 && routed().len() == 1);
}

#[test]
fn a_new_down_over_a_stale_subscriber_entry_is_claimed_again_by_the_subscriber() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 33);
    // its up is skipped
    rig.walk(33, DOWN);
    assert!(rig.walk(33, DOWN));
    assert_eq!(rig.entry(33), subscriber(0));
    assert!(
        rig.capture.counters().stale() == 1 && rig.capture.counters().claimed_subscriber() == 2
    );
}

#[test]
fn each_outcome_has_its_own_counter() {
    const SCRIPT: [(u32, u32); 8] = [
        (40, DOWN),
        (41, DOWN),
        (41, REPEAT),
        (42, DOWN),
        (40, UP),
        (41, UP),
        (42, UP),
        (42, UP),
    ];
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 41);
    let (mut consumed, mut passed) = (0, 0);
    for (code, flags) in SCRIPT {
        if rig.walk(code, flags) {
            consumed += 1;
        } else {
            passed += 1;
        }
        if (code, flags) == (42, DOWN) {
            // claimed after the walk, as the stock walker does
            rig.claim_view(42, 0x7);
        }
    }
    // consumed: 41 down, repeat, up and 42's first up; passed: the rest, 42's second up included
    assert!(consumed == 4 && passed == 4);
    assert!(
        rig.capture.counters().routed() == 1 && rig.capture.counters().claimed_subscriber() == 1
    );
    assert_eq!(rig.capture.counters().claimed_view(), 1);
    assert!(rig.capture.counters().orphan() == 0 && rig.capture.counters().stale() == 0);
    assert_eq!(rig.capture.counters().masked(), 0);
}

#[test]
fn the_flags_of_a_synthetic_up_are_the_reserved_bit_alone() {
    assert_eq!(KeyFlags::synthetic_up().raw(), SYNTHETIC);
}

impl Rig {
    /// A release the decoder dropped, delivered from the UI loop.
    fn drop_up(&self, code: u32, flags: u32) {
        KeyWalk::new(&self.capture, &self.subscribers)
            .deliver_dropped(PanelCode::new(code), KeyFlags::new(flags));
    }
}

/// The (flags << 8 | code) words that subscriber `n` saw, in order.
fn seen_words(subscriber: usize) -> Vec<u32> {
    SEEN.with(|seen| seen.borrow()[subscriber].clone())
}

#[test]
fn a_dropped_up_clears_the_stale_entry_of_a_firmware_key() {
    let rig = Rig::new();
    rig.walk(5, DOWN);
    assert_eq!(rig.entry(5), FIRMWARE);
    rig.drop_up(5, UP);
    assert_eq!(rig.entry(5), None);
    assert_eq!(rig.capture.counters().stale(), 0);
    // the next down is a first down, not a stale one
    rig.walk(5, DOWN);
    assert_eq!(rig.capture.counters().stale(), 0);
}

#[test]
fn every_subscriber_is_offered_a_dropped_up_once_with_the_key_and_the_release_flags() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    rig.subscribe(sub1);
    rig.walk(5, DOWN);
    rig.drop_up(5, UP | 0x2);
    assert_eq!(seen_words(0), [DOWN << 8 | 5, (UP | 0x2) << 8 | 5]);
    assert_eq!(seen_words(1), seen_words(0));
}

#[test]
fn a_dropped_up_is_a_release_even_when_the_word_has_the_press_bit() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    rig.drop_up(5, DOWN | UP);
    assert_eq!(seen_words(0), [UP << 8 | 5]);
}

#[test]
fn a_dropped_up_of_a_key_with_no_entry_changes_nothing_and_reaches_the_subscribers() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    rig.drop_up(9, UP);
    assert_eq!(rig.entry(9), None);
    assert_eq!(seen(0), 1);
    assert_eq!(rig.capture.counters().orphan(), 0);
}

#[test]
fn a_dropped_up_of_a_claimed_key_clears_the_entry_of_its_subscriber() {
    let rig = Rig::new();
    rig.subscribe(sub0);
    claims(0, 3);
    rig.walk(3, DOWN);
    assert_eq!(rig.entry(3), subscriber(0));
    rig.drop_up(3, UP);
    assert_eq!(rig.entry(3), None);
}

#[test]
fn a_dropped_up_of_a_key_a_view_holds_is_routed_to_the_view_and_clears_the_entry() {
    let rig = Rig::new();
    rig.walk(7, DOWN);
    rig.claim_view(7, 0x0102);
    rig.drop_up(7, UP);
    assert_eq!(rig.entry(7), None);
    assert_eq!(routed(), [(0x0102, 7, UP)]);
}

#[test]
fn a_dropped_up_of_an_orphan_key_is_consumed_once() {
    let rig = Rig::new();
    rig.walk(7, DOWN);
    rig.claim_view(7, 0x0102);
    rig.unwind(0x0102, false);
    assert_eq!(rig.entry(7), ORPHAN);
    rig.drop_up(7, UP);
    assert_eq!(rig.entry(7), None);
    assert_eq!(rig.capture.counters().orphan(), 1);
    assert!(routed().is_empty());
}

#[test]
fn a_dropped_up_of_a_key_past_the_table_is_counted_and_clears_nothing() {
    let rig = Rig::new();
    rig.walk(5, DOWN);
    rig.drop_up(200, UP);
    assert_eq!(rig.capture.counters().range(), 1);
    assert_eq!(rig.entry(5), FIRMWARE);
}
