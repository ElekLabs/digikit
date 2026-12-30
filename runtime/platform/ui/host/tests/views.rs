//! The view pool of core/ui: open, close, close all of an owner, a full pool, and what the firmware may still call before it removes a view.
use dkui_host::session;
use std::ffi::c_int;

extern "C" {
    fn vw_reset();
    fn vw_open(owner: usize, flags: u32, tag: c_int, with_key: c_int, with_closed: c_int) -> usize;
    fn vw_open_no_draw() -> usize;
    fn vw_open_null() -> usize;
    fn vw_set_closed_reopens(tag: c_int, reopen_with_tag: c_int);
    fn vw_reopened() -> usize;
    fn vw_close(h: usize);
    fn vw_close_owner(owner: usize) -> u32;
    fn vw_gone(slot: u32);
    fn vw_draw(slot: u32);
    fn vw_walk(slot: u32, code: u32, flags: u32) -> c_int;
    fn vw_receiver(code: u32) -> u32;
    fn vw_cookie(slot: u32) -> u32;
    fn vw_route(cookie: u32, code: u32, flags: u32) -> c_int;
    fn vw_counter(which: c_int) -> u32;
    fn vw_ho_start();
    fn vw_ho_end();
    fn vw_ho_event(code: u32, flags: u32);
    fn vw_ho_state(what: c_int) -> c_int;
    fn vw_poll(now: u32, per_s: u32);
    fn vw_open_id(owner: usize, flags: u32, tag: c_int, id_n: c_int) -> usize;
    fn vw_toggle(owner: usize, tag: c_int, id_n: c_int) -> usize;
    fn vw_status() -> i32;
    fn vw_open_no_id() -> usize;
    fn vw_open_tick(owner: usize, tag: c_int, ms: u32) -> usize;
    fn vw_open_size(from_struct: c_int, delta: c_int) -> usize;
    fn vw_ticks(tag: c_int) -> c_int;
    fn vw_is_overlay(slot: u32) -> c_int;
    fn vw_tick_source(tag: c_int) -> u32;
    fn vw_encoder(slot: u32, encoder: u32, delta: i32, coarse: u32) -> c_int;
    fn vw_input(tag: c_int, field: c_int) -> i32;
    fn vw_set_key_result(r: c_int);
    fn vw_fail_push(on: c_int);
    fn vw_set_key_mode(mode: c_int);
    fn vw_set_self(h: usize);
    fn vw_opened() -> usize;
    fn vw_set_key_down(on: c_int);
    fn vw_defer_poll();
    fn vw_defer_pending() -> u32;
    fn vw_fail_poll(on: c_int);
    fn vw_poll_starts() -> c_int;
    fn vw_used() -> u32;
    fn vw_ready() -> c_int;
    fn vw_reinit();
    fn vw_count(what: c_int, tag: c_int) -> c_int;
    fn vw_seen(kind: c_int, tag: c_int) -> u32;
    fn rt_source() -> u32;
    fn rt_set_source(s: u32);
    fn vw_last_flags(tag: c_int) -> u32;
    fn vw_pushed_overlay() -> u32;
    fn vw_closed_view(i: c_int) -> u32;
    fn vw_canvas_width() -> u32;
    fn vw_events() -> c_int;
    fn vw_event(i: c_int, field: c_int) -> u32;
    fn vw_script(
        kind: c_int,
        tag: c_int,
        step: c_int,
        op: c_int,
        a: usize,
        new_tag: c_int,
        flags: u32,
    );
    fn vw_script_results() -> c_int;
    fn vw_script_result(i: c_int) -> usize;
    fn vw_trace_clear();
    fn vw_trace_len() -> c_int;
    fn vw_trace(i: c_int) -> u32;
    fn vw_defer_fill(n: c_int);
    fn vw_set_fw_top(view: u32);
    fn vw_set_chords(h: usize, which: c_int, count: u32, modal: u32) -> i32;
    fn vw_top_page() -> c_int;
    fn vw_page(field: c_int) -> u32;
}

/// The log events the pool asked for, as (kind, owner, a, b).
fn events() -> Vec<(u32, u32, u32, u32)> {
    (0..unsafe { vw_events() })
        .map(|i| unsafe {
            (
                vw_event(i, 0),
                vw_event(i, 1),
                vw_event(i, 2),
                vw_event(i, 3),
            )
        })
        .collect()
}

// `DK_LOG_F_KEEP` of sdk/decl `[log] f_keep`: every event of the pool carries it
const KEEP: u32 = 16;
fn all_kept() -> bool {
    (0..unsafe { vw_events() }).all(|i| unsafe { vw_event(i, 4) } == KEEP)
}

// the kinds of sdk/decl `[[log.kind]]`
const VIEW_OPENED: u32 = 54;
const VIEW_CLOSED: u32 = 55;

const OVERLAY: u32 = 1;
const VIEWS: usize = dkrt_sdk::input::UI_VIEWS as usize;
const DRAWS: c_int = 0;
const KEYS: c_int = 1;
const CLOSED: c_int = 2;
const PUSHES: c_int = 3;
const CLOSES: c_int = 4;
const INVALIDATES: c_int = 5;
const LAST_KEY: c_int = 6;
const NAMED: u32 = 29; // the panel code of PLAY (key 20), a key with no default role (see tests/c/views.c: code = key + 9)
const KEY_PLAY: i32 = 20; // the logical key of NAMED
const UNNAMED: u32 = 7;
const FIRMWARE: u32 = 1 << 24; // the receiver `FIRMWARE` of core/input's capture table

/// What the `input` of every view of the harness answers for a key press.
fn answers(result: c_int) {
    unsafe { vw_set_key_result(result) };
}
fn slot(h: usize) -> u32 {
    ((h & 0xff) - 1) as u32
}
fn open(owner: usize, flags: u32, tag: c_int) -> usize {
    unsafe { vw_open(owner, flags, tag, 1, 1) }
}
fn count(what: c_int, tag: c_int) -> c_int {
    unsafe { vw_count(what, tag) }
}
fn fresh() -> std::sync::MutexGuard<'static, ()> {
    let g = session();
    unsafe { vw_reset() };
    g
}

#[test]
fn a_view_opens_draws_and_closes_when_the_firmware_removes_it() {
    let _g = fresh();
    let h = open(1, 0, 0);
    assert_ne!(h, 0);
    assert_eq!(count(PUSHES, 0), 1);
    unsafe { vw_draw(slot(h)) };
    assert_eq!(count(DRAWS, 0), 1);
    assert_eq!(unsafe { vw_canvas_width() }, 128);
    unsafe { vw_close(h) };
    assert_eq!(count(CLOSES, 0), 1);
    // the firmware only flagged the view: it is still used, and `closed` has not run
    assert_eq!((unsafe { vw_used() }, count(CLOSED, 0)), (1, 0));
    // and it is not drawn any more
    unsafe { vw_draw(slot(h)) };
    assert_eq!(count(DRAWS, 0), 1);
    unsafe { vw_gone(slot(h)) };
    assert_eq!((unsafe { vw_used() }, count(CLOSED, 0)), (0, 1));
}

#[test]
fn a_bad_desc_opens_nothing() {
    let _g = fresh();
    assert_eq!(unsafe { vw_open_null() }, 0);
    assert_eq!(unsafe { vw_open_no_draw() }, 0);
    assert_eq!(unsafe { vw_open(1, 2, 0, 0, 0) }, 0, "an unknown flag");
    assert_eq!(count(PUSHES, 0), 0);
}

#[test]
fn a_view_the_firmware_could_not_make_leaves_no_slot_taken() {
    let _g = fresh();
    unsafe { vw_fail_push(1) };
    assert_eq!(open(1, 0, 0), 0);
    unsafe { vw_fail_push(0) };
    for i in 0..VIEWS {
        assert_ne!(open(1, 0, i as c_int), 0, "slot {i}");
    }
}

#[test]
fn a_full_pool_refuses_and_a_removed_view_gives_its_slot_back() {
    let _g = fresh();
    let hs: Vec<usize> = (0..VIEWS).map(|i| open(1, 0, i as c_int)).collect();
    assert!(hs.iter().all(|&h| h != 0));
    assert_eq!(open(1, 0, 5), 0);
    // closing alone does not free the slot: the firmware may still call the view
    unsafe { vw_close(hs[1]) };
    assert_eq!(open(1, 0, 5), 0);
    unsafe { vw_gone(slot(hs[1])) };
    let h = open(1, 0, 5);
    assert_ne!(h, 0);
    assert_eq!(slot(h), slot(hs[1]));
}

#[test]
fn a_handle_is_dead_after_its_view_closed_even_when_the_slot_is_reused() {
    let _g = fresh();
    let old = open(1, 0, 0);
    unsafe { vw_close(old) };
    unsafe { vw_gone(slot(old)) };
    let new = open(1, 0, 1);
    assert_eq!(slot(new), slot(old));
    assert_ne!(new, old);
    unsafe { vw_close(old) }; // the old handle must not close the new view
    unsafe { vw_close(old) };
    assert_eq!(
        count(CLOSES, 0),
        1,
        "the old handle reached the firmware no more"
    );
    unsafe { vw_draw(slot(new)) };
    assert_eq!(count(DRAWS, 1), 1);
}

#[test]
fn closing_twice_asks_the_firmware_once() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_close(h) };
    unsafe { vw_close(h) };
    assert_eq!(count(CLOSES, 0), 1);
    unsafe { vw_close(0) };
    unsafe { vw_close(0xffff) };
    assert_eq!(count(CLOSES, 0), 1);
}

#[test]
fn closed_may_open_a_view_in_the_slot_that_just_became_free() {
    let _g = fresh();
    unsafe { vw_set_closed_reopens(0, 1) };
    let hs: Vec<usize> = (0..VIEWS).map(|i| open(1, 0, i as c_int)).collect();
    unsafe { vw_close(hs[0]) };
    unsafe { vw_gone(slot(hs[0])) };
    assert_ne!(
        unsafe { vw_reopened() },
        0,
        "the pool was full until the slot was freed"
    );
    assert_eq!(unsafe { vw_used() }, VIEWS as u32);
}

#[test]
fn closing_an_owner_closes_its_views_and_calls_nothing_of_them() {
    let _g = fresh();
    let a = open(1, 0, 0);
    let b = open(2, 0, 1);
    let c = open(1, OVERLAY, 2);
    assert_eq!(unsafe { vw_close_owner(1) }, 2);
    assert_eq!(count(CLOSES, 0), 2);
    let closed_views: Vec<u32> = (0..2).map(|i| unsafe { vw_closed_view(i) }).collect();
    assert_eq!(closed_views, [0x1000 + slot(a), 0x1000 + slot(c)]);
    // the firmware may still draw and send keys before it removes them
    unsafe { vw_draw(slot(a)) };
    unsafe { vw_walk(slot(a), NAMED, 1) };
    unsafe { vw_gone(slot(a)) };
    unsafe { vw_gone(slot(c)) };
    assert_eq!(
        (
            count(DRAWS, 0),
            count(KEYS, 0),
            count(CLOSED, 0),
            count(CLOSED, 2)
        ),
        (0, 0, 0, 0)
    );
    // the other owner's view is untouched
    unsafe { vw_draw(slot(b)) };
    assert_eq!((count(DRAWS, 1), unsafe { vw_used() }), (1, 1));
}

#[test]
fn closing_an_owner_with_a_view_that_is_closing_already() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_close(a) };
    assert_eq!(unsafe { vw_close_owner(1) }, 0, "it was closed before");
    assert_eq!(count(CLOSES, 0), 1);
    unsafe { vw_gone(slot(a)) };
    assert_eq!(count(CLOSED, 0), 0, "the owner is gone: no closed call");
}

#[test]
fn a_full_screen_view_gets_the_named_key_and_decides_if_it_is_used() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(slot(h), NAMED, 0x11) }, 1);
    assert_eq!(
        (count(KEYS, 0), count(LAST_KEY, 0), unsafe {
            vw_last_flags(0)
        }),
        (1, KEY_PLAY, 0x11)
    );
    unsafe { vw_set_key_result(0) };
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED + 1, 1) },
        0,
        "not used: passes on"
    );
    assert_eq!(
        unsafe { vw_receiver(NAMED + 1) },
        FIRMWARE,
        "and stays the firmware's"
    );
}

#[test]
fn a_full_screen_view_passes_a_key_without_a_name_and_does_not_call_key() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(slot(h), UNNAMED, 1) }, 0);
    assert_eq!(count(KEYS, 0), 0);
    assert_eq!(
        unsafe { vw_receiver(UNNAMED) },
        FIRMWARE,
        "the stock firmware gets the press and so the release"
    );
    assert_eq!(unsafe { vw_walk(slot(h), UNNAMED, FLAG_UP) }, 0);
    assert_eq!(unsafe { vw_receiver(UNNAMED) }, 0);
}

#[test]
fn an_overlay_passes_every_key_on_and_never_calls_key() {
    let _g = fresh();
    let h = open(1, OVERLAY, 0);
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(slot(h), NAMED, 1) }, 0);
    assert_eq!(count(KEYS, 0), 0);
    assert_eq!(unsafe { vw_pushed_overlay() }, 1 << slot(h));
    unsafe { vw_close(h) };
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, 1) },
        0,
        "still an overlay while it closes"
    );
}

#[test]
fn a_full_screen_view_without_key_follows_the_key_default_and_a_closing_one_follows_it_too() {
    let _g = fresh();
    let h = unsafe { vw_open(1, 0, 0, 0, 0) };
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, 1) },
        0,
        "PLAY passes by the key default"
    );
    let g = open(1, 0, 1);
    unsafe { vw_close(g) };
    assert_eq!(
        unsafe { vw_walk(slot(g), NAMED, 1) },
        0,
        "a closing view passes PLAY on by the key default: the transport is the firmware's"
    );
    assert_eq!(
        unsafe { vw_walk(slot(g), code_of(keys::TRIG1), 1) },
        1,
        "and still stops a TRIG, which must not change a hidden step"
    );
    assert_eq!(count(KEYS, 1), 0);
}

// the fields of `vw_input`: the number of calls, then the kind, control, flags, delta and coarse of the last event
const CALLS: c_int = 0;
const KIND: c_int = 1;
const CONTROL: c_int = 2;
const FLAGS: c_int = 3;
const DELTA: c_int = 4;
const COARSE: c_int = 5;
const KIND_KEY: i32 = dkrt_sdk::input::INPUT_KEY as i32;
const KIND_ENCODER: i32 = dkrt_sdk::input::INPUT_ENCODER as i32;

#[test]
fn the_input_callback_gets_the_keys_as_events() {
    let _g = fresh();
    let h = open(1, 0, 0);
    answers(1);
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, 1) },
        1,
        "its answer is used"
    );
    assert_eq!(
        (
            unsafe { vw_input(0, CALLS) },
            unsafe { vw_input(0, KIND) },
            unsafe { vw_input(0, CONTROL) },
            unsafe { vw_input(0, FLAGS) }
        ),
        (1, KIND_KEY, KEY_PLAY, 1)
    );
    answers(0);
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, 0) },
        1,
        "the release of a taken key goes to its view and is consumed, whatever the callback answers"
    );
    assert_eq!(unsafe { vw_input(0, FLAGS) }, 0, "a release with no bit");
    assert_eq!(unsafe { vw_input(0, CALLS) }, 2);
}

/// The key events of the firmware, the flags of `dk_input_event` and of the module's `input`: a press taken by the view, then each event as the firmware stamps it.
#[test]
fn the_firmware_bits_of_a_key_event_reach_input_unchanged() {
    use dkrt_sdk::input::{
        INPUT_FLAG_DOUBLE as DOUBLE, INPUT_FLAG_DOWN as DOWN, INPUT_FLAG_FUNC as FUNC,
        INPUT_FLAG_HOLD as HOLD, INPUT_FLAG_LONG_HOLD as LONG_HOLD, INPUT_FLAG_REPEAT as REPEAT,
        INPUT_FLAG_TAP as TAP,
    };
    let _g = fresh();
    let h = open(1, 0, 0);
    answers(1);
    let seen = |flags: u32| {
        unsafe { vw_walk(slot(h), NAMED, flags) };
        unsafe { vw_input(0, FLAGS) as u32 }
    };
    assert_eq!(seen(DOWN), DOWN, "a press");
    assert_eq!(seen(DOWN | REPEAT), DOWN | REPEAT, "a repeat of it");
    assert_eq!(seen(DOWN | REPEAT | HOLD), DOWN | REPEAT | HOLD, "the hold");
    assert_eq!(
        seen(DOWN | REPEAT | LONG_HOLD),
        DOWN | REPEAT | LONG_HOLD,
        "the long hold"
    );
    assert_eq!(seen(TAP), TAP, "the tap release of a held key");
    assert_eq!(seen(FUNC | DOWN), FUNC | DOWN, "FUNC and a press");
    assert_eq!(
        seen(FUNC),
        FUNC,
        "the release of it, no tap: another key went down"
    );
    assert_eq!(seen(DOUBLE | DOWN), DOUBLE | DOWN, "a double press");
    assert_eq!(
        seen(DOUBLE | FUNC | TAP),
        DOUBLE | FUNC | TAP,
        "the release of a double with FUNC"
    );
    // every other bit of the firmware's word is cleared
    assert_eq!(seen(0x0f00_0000 | 0x180 | DOWN | TAP), DOWN | TAP);
}

#[test]
fn the_release_made_up_when_the_view_closes_has_no_flag_bit_and_no_tap() {
    let _g = fresh();
    unsafe { vw_set_closed_reopens(0, 1) };
    let h = open(1, 0, 0);
    answers(1);
    unsafe { vw_walk(slot(h), NAMED, 1) };
    assert_eq!(unsafe { vw_input(0, FLAGS) }, 1);
    unsafe { vw_close(h) };
    unsafe { vw_gone(slot(h)) };
    assert_eq!(unsafe { vw_input(0, CALLS) }, 2, "the made-up release");
    assert_eq!(
        (unsafe { vw_input(0, KIND) }, unsafe { vw_input(0, FLAGS) }),
        (KIND_KEY, 0),
        "a key release with no bit: not even tap"
    );
}

#[test]
fn an_encoder_turn_has_the_func_bit_while_the_func_key_is_down() {
    let _g = fresh();
    let h = open(1, 0, 0);
    answers(0);
    let func = code_of(keys::FUNC);
    let turn = || {
        unsafe { vw_encoder(slot(h), 0, 1, 0) };
        unsafe { vw_input(0, FLAGS) }
    };
    assert_eq!(turn(), 0, "FUNC is up");
    unsafe { vw_walk(slot(h), func, PRESS) };
    assert_eq!(
        turn(),
        dkrt_sdk::input::INPUT_FLAG_FUNC as i32,
        "FUNC is down: the FUNC bit and no other"
    );
    unsafe { vw_walk(slot(h), func, FLAG_UP) };
    assert_eq!(turn(), 0, "FUNC is up again");
}

#[test]
fn an_encoder_turn_has_no_flag_bit_without_func_and_an_overlay_gets_no_input() {
    let _g = fresh();
    let h = open(1, 0, 0);
    answers(0);
    unsafe { vw_encoder(slot(h), 8, 1, 0) };
    assert_eq!(
        (
            unsafe { vw_input(0, KIND) },
            unsafe { vw_input(0, CONTROL) },
            unsafe { vw_input(0, FLAGS) }
        ),
        (KIND_ENCODER, 8, 0),
        "the level encoder is control 8"
    );
    let o = open(1, OVERLAY, 1);
    answers(1);
    assert_eq!(unsafe { vw_walk(slot(o), NAMED, 0x03) }, 0);
    assert_eq!(unsafe { vw_encoder(slot(o), 0, 1, 0) }, 0);
    assert_eq!(unsafe { vw_input(1, CALLS) }, 0, "an overlay gets nothing");
}

#[test]
fn an_encoder_turn_reaches_the_input_callback_and_is_used() {
    let _g = fresh();
    let h = open(1, 0, 0);
    answers(0);
    assert_eq!(
        unsafe { vw_encoder(slot(h), 3, -2, 1) },
        1,
        "used whatever a key would answer"
    );
    assert_eq!(
        [
            unsafe { vw_input(0, CALLS) },
            unsafe { vw_input(0, KIND) },
            unsafe { vw_input(0, CONTROL) },
            unsafe { vw_input(0, DELTA) },
            unsafe { vw_input(0, COARSE) }
        ],
        [1, KIND_ENCODER, 3, -2, 1]
    );
}

#[test]
fn a_turn_is_taken_without_an_input_callback_and_passes_for_an_overlay() {
    let _g = fresh();
    let h = open(1, 0, 0);
    assert_eq!(
        unsafe { vw_encoder(slot(h), 0, 1, 0) },
        1,
        "no callback: a full-screen view takes every turn"
    );
    let o = open(1, OVERLAY, 1);
    answers(1);
    assert_eq!(unsafe { vw_encoder(slot(o), 0, 1, 0) }, 0);
    assert_eq!(
        unsafe { vw_input(1, CALLS) },
        0,
        "an overlay gets no events"
    );
    assert_eq!(unsafe { vw_walk(slot(o), NAMED, 1) }, 0);
    assert_eq!(unsafe { vw_input(1, CALLS) }, 0);
}

#[test]
fn a_closing_view_takes_a_turn_without_a_call() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_close(h) };
    assert_eq!(unsafe { vw_encoder(slot(h), 0, 1, 0) }, 1);
    assert_eq!(unsafe { vw_input(0, CALLS) }, 0);
}

#[test]
fn the_owner_unloading_takes_the_input_callback_with_it() {
    let _g = fresh();
    let h = open(7, 0, 0);
    answers(0);
    unsafe { vw_close_owner(7) };
    assert_eq!(
        unsafe { vw_encoder(slot(h), 0, 1, 0) },
        1,
        "still on the stack: taken"
    );
    assert_eq!(unsafe { vw_input(0, CALLS) }, 0);
}

#[test]
fn poll_asks_for_a_redraw_of_each_open_view_only() {
    let _g = fresh();
    let a = open(1, 0, 0);
    open(1, OVERLAY, 1);
    unsafe { vw_poll(0, 1500) };
    assert_eq!(count(INVALIDATES, 0), 2);
    unsafe { vw_close(a) };
    unsafe { vw_poll(0, 1500) };
    assert_eq!(count(INVALIDATES, 0), 3);
}

#[test]
fn calls_with_a_slot_outside_the_pool_do_nothing() {
    let _g = fresh();
    unsafe {
        vw_draw(99);
        vw_gone(99);
        assert_eq!(vw_walk(99, NAMED, 1), 0);
        vw_gone(0); // a free slot
    }
    assert_eq!(unsafe { vw_used() }, 0);
}

#[test]
fn a_view_whose_poll_cannot_start_is_not_opened_and_its_closed_never_runs() {
    let _g = fresh();
    unsafe { vw_fail_poll(1) };
    assert_eq!(open(1, 0, 0), 0);
    assert_eq!(count(PUSHES, 0), 0, "the firmware view was not made");
    assert_eq!((unsafe { vw_used() }, count(CLOSED, 0)), (0, 0));
    unsafe { vw_fail_poll(0) };
    // nothing is stuck: every slot is still free
    for i in 0..VIEWS {
        assert_ne!(open(1, 0, i as c_int), 0, "slot {i}");
    }
    assert_eq!(unsafe { vw_poll_starts() } as usize, 1 + VIEWS);
}

const PRESS: u32 = dkrt_sdk::input::UI_KEY_DOWN;
const RELEASE: u32 = 0x10; // a release event: bit 0 clear

#[test]
fn a_view_opened_in_a_key_press_is_pushed_after_the_release_which_the_old_view_takes() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_set_key_down(1) };
    assert_eq!(
        unsafe { vw_walk(slot(a), NAMED, PRESS) },
        1,
        "the module returned 0, but the press queued the push: taken, not passed on"
    );
    assert_ne!(
        unsafe { vw_receiver(NAMED) },
        FIRMWARE,
        "claimed for the view"
    );
    let b = unsafe { vw_opened() };
    assert_ne!(b, 0, "the handle is given at once");
    assert_eq!(count(PUSHES, 0), 1, "only the first view is on the stack");
    assert_eq!(events().len(), 1, "and only that one was logged");
    unsafe { vw_defer_poll() };
    assert_eq!(count(PUSHES, 0), 1, "the key is still down");
    // the release event goes to the view that is on top: it takes it, though the module says 0
    unsafe { vw_set_key_mode(0) };
    assert_eq!(unsafe { vw_walk(slot(a), NAMED, RELEASE) }, 1);
    assert_eq!(count(PUSHES, 0), 1);
    unsafe { vw_defer_poll() };
    assert_eq!(count(PUSHES, 0), 2, "pushed after the release");
    assert_eq!(
        events().len(),
        2,
        "logged when it was pushed, not when it was asked for"
    );
    assert_eq!(unsafe { vw_defer_pending() }, 0);
    unsafe { vw_draw(slot(b)) };
    assert_eq!(count(DRAWS, 5), 1, "and drawn");
}

#[test]
fn a_view_that_waits_for_its_push_is_not_drawn_or_polled_and_takes_no_key() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    let b = unsafe { vw_opened() };
    unsafe { vw_draw(slot(b)) };
    assert_eq!(count(DRAWS, 5), 0);
    assert_eq!(unsafe { vw_walk(slot(b), NAMED + 1, PRESS) }, 0);
    unsafe { vw_poll(0, 1500) };
    assert_eq!(count(INVALIDATES, 0), 1, "only the open view is redrawn");
    assert_eq!(unsafe { vw_used() }, 2, "but its slot is taken");
}

/// A view whose push waits for a key release is not on the firmware stack yet: the firmware offers it nothing, and the pool answers a key and a turn alike with "not used" (the
/// stock view below, which is still the top view, gets both). Once pushed it takes both.
#[test]
fn a_view_waiting_for_its_push_takes_neither_a_key_nor_a_turn() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_set_key_down(1) };
    assert_eq!(
        unsafe { vw_walk(slot(a), NAMED, PRESS) },
        1,
        "the press queued the push: taken"
    );
    let b = unsafe { vw_opened() };
    answers(1);
    assert_eq!(unsafe { vw_walk(slot(b), NAMED + 1, PRESS) }, 0, "key");
    assert_eq!(unsafe { vw_encoder(slot(b), 0, 1, 0) }, 0, "turn");
    assert_eq!(unsafe { vw_input(1, CALLS) }, 0, "no callback ran");
    unsafe { vw_set_key_mode(0) };
    assert_eq!(unsafe { vw_walk(slot(a), NAMED, RELEASE) }, 1);
    unsafe { vw_defer_poll() };
    assert_eq!(count(PUSHES, 0), 2, "pushed after the release");
    assert_eq!(
        unsafe { vw_encoder(slot(b), 0, 1, 0) },
        1,
        "on the stack: taken"
    );
}

#[test]
fn closing_a_view_in_a_key_press_waits_for_the_release_too() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_self(a) };
    unsafe { vw_set_key_mode(2) };
    unsafe { vw_set_key_down(1) };
    assert_eq!(
        unsafe { vw_walk(slot(a), NAMED, PRESS) },
        1,
        "the press queued the close: taken"
    );
    assert_eq!(count(CLOSES, 0), 0, "the view stays on the stack");
    unsafe { vw_set_key_mode(0) };
    unsafe { vw_defer_poll() };
    assert_eq!(count(CLOSES, 0), 0, "key down");
    assert_eq!(
        unsafe { vw_walk(slot(a), NAMED, RELEASE) },
        1,
        "the release does not reach the view below"
    );
    unsafe { vw_defer_poll() };
    assert_eq!(count(CLOSES, 0), 1);
    assert_eq!(unsafe { vw_close_owner(1) }, 0);
}

#[test]
fn a_close_outside_a_key_press_is_at_once() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_close(a) };
    assert_eq!(count(CLOSES, 0), 1);
}

#[test]
fn without_a_release_event_the_key_state_ends_the_wait() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_set_key_down(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    unsafe { vw_defer_poll() };
    unsafe { vw_set_key_down(0) };
    unsafe { vw_defer_poll() };
    unsafe { vw_defer_poll() };
    assert_eq!(count(PUSHES, 0), 1, "the key must stay up for three polls");
    unsafe { vw_defer_poll() };
    assert_eq!(count(PUSHES, 0), 2);
}

#[test]
fn closing_a_handle_that_waits_for_its_push_ends_it_with_closed_and_no_push() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    let b = unsafe { vw_opened() };
    unsafe { vw_close(b) };
    assert_eq!(count(CLOSED, 5), 1);
    assert_eq!(unsafe { vw_defer_pending() }, 0);
    unsafe { vw_walk(slot(a), NAMED, RELEASE) };
    unsafe { vw_defer_poll() };
    assert_eq!(count(PUSHES, 0), 1, "nothing was pushed");
    assert_eq!(unsafe { vw_used() }, 1);
}

#[test]
fn an_owner_that_unloads_while_its_view_waits_for_the_push_drops_it() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    assert_eq!(unsafe { vw_defer_pending() }, 1);
    unsafe { vw_close_owner(1) };
    assert_eq!(unsafe { vw_defer_pending() }, 0);
    unsafe { vw_set_key_mode(0) };
    unsafe { vw_walk(slot(a), NAMED, RELEASE) };
    unsafe { vw_defer_poll() };
    assert_eq!(count(PUSHES, 0), 1, "no push for the unloaded owner");
    assert_eq!(count(CLOSED, 5), 0, "and nothing of its code is called");
    unsafe { vw_gone(slot(a)) };
    assert_eq!(unsafe { vw_used() }, 0, "all slots free");
}

#[test]
fn a_deferred_push_that_fails_tells_the_module_with_closed() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    unsafe { vw_fail_push(1) };
    unsafe { vw_walk(slot(a), NAMED, RELEASE) };
    unsafe { vw_defer_poll() };
    assert_eq!(count(CLOSED, 5), 1);
    assert_eq!(unsafe { vw_used() }, 1, "the slot is free again");
}

#[test]
fn a_full_queue_refuses_the_open_and_takes_no_slot() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    // the pool has room for four views: the first is open, the key opens three more, then the pool is full, not the queue
    for _ in 0..3 {
        unsafe { vw_walk(slot(a), NAMED, PRESS) };
        assert_ne!(unsafe { vw_opened() }, 0);
        unsafe { vw_walk(slot(a), NAMED, RELEASE) }; // the key comes up: the next press is a new down
    }
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    assert_eq!(unsafe { vw_opened() }, 0, "no slot left");
    assert_eq!(unsafe { vw_used() }, VIEWS as u32);
}

#[test]
fn the_pool_logs_when_a_view_is_pushed_and_when_it_leaves_the_stack() {
    let _g = fresh();
    let h = open(7, OVERLAY, 0);
    let s = slot(h);
    assert_eq!(
        events(),
        [(VIEW_OPENED, 7, OVERLAY, s)],
        "pushed: owner, flags, slot"
    );
    unsafe { vw_close(h) };
    assert_eq!(
        events().len(),
        1,
        "a close request is no event: the view is still on the stack"
    );
    unsafe { vw_gone(s) };
    assert_eq!(
        events()[1],
        (VIEW_CLOSED, 7, s, 0),
        "the firmware removed it"
    );
    assert!(
        all_kept(),
        "both events carry the keep flag, so a card without the debug module keeps them"
    );
}

// ---- the key capture seams (docs/plans/shortcuts.md 8.5, 8.5a, 8.10 tests 2 and 5) ----
const KC_ORPHAN: c_int = 2; // the order of `Counters` (core/input keys/src/counters.rs)
const ROUTED: u32 = 3 << 24;
const ORPHAN: u32 = 4 << 24;
const NOBODY: u32 = ROUTED | 0xff; // a cookie that names no slot (`SlotCookie::nobody`)
const FLAG_UP: u32 = 0x10;

fn routed(h: usize) -> u32 {
    ROUTED | unsafe { vw_cookie(slot(h)) }
}

#[test]
fn a_view_that_takes_a_press_gets_its_repeat_and_its_release_through_the_route() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(slot(h), NAMED, PRESS) }, 1);
    assert_eq!(unsafe { vw_receiver(NAMED) }, routed(h));
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, 0x09) },
        1,
        "a repeat encoded as a press"
    );
    assert_eq!(unsafe { vw_walk(slot(h), NAMED, FLAG_UP) }, 1);
    assert_eq!(count(KEYS, 0), 3);
    assert_eq!(unsafe { vw_last_flags(0) }, FLAG_UP);
    assert_eq!(
        unsafe { vw_receiver(NAMED) },
        0,
        "the release clears the entry"
    );
}

#[test]
fn a_view_never_sees_the_release_of_a_press_it_did_not_take() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    assert_eq!(unsafe { vw_walk(slot(h), NAMED, PRESS) }, 0);
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, 0x09) },
        0,
        "its repeat passes too"
    );
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, FLAG_UP) },
        0,
        "the release goes to the stock walker"
    );
    assert_eq!(
        count(KEYS, 0),
        1,
        "the key callback ran once, for the press"
    );
}

#[test]
fn a_closing_view_gets_the_synthetic_up_before_its_slot_is_free_and_closed_after_it() {
    let _g = fresh();
    unsafe { vw_set_closed_reopens(0, 1) };
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    unsafe { vw_walk(slot(h), NAMED, PRESS) };
    unsafe { vw_close(h) };
    // the firmware removes the view with the key still down
    unsafe { vw_gone(slot(h)) };
    assert_eq!(count(KEYS, 0), 2, "the press and the synthetic release");
    assert_eq!(
        unsafe { vw_last_flags(0) },
        0,
        "a made-up release has no bit: it is not a tap"
    );
    assert_eq!(count(LAST_KEY, 0), KEY_PLAY);
    assert_eq!(count(CLOSED, 0), 1);
    assert_eq!(unsafe { vw_receiver(NAMED) }, ORPHAN);
    // the real release is the owner's: consumed once, the module is not called again
    assert_eq!(unsafe { vw_walk(slot(h), NAMED, FLAG_UP) }, 1);
    assert_eq!(count(KEYS, 0), 2);
    assert_eq!(unsafe { vw_receiver(NAMED) }, 0);
    assert_eq!(unsafe { vw_counter(KC_ORPHAN) }, 1);
}

#[test]
fn a_key_callback_cannot_open_or_close_a_view_during_the_synthetic_up() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    unsafe { vw_walk(slot(h), NAMED, PRESS) };
    // from now on the key callback opens a view and closes itself on every event with a release flag
    unsafe { vw_set_key_mode(3) };
    unsafe { vw_set_self(h) };
    unsafe { vw_gone(slot(h)) };
    assert_eq!(
        unsafe { vw_opened() },
        0,
        "the open during the synthetic up is refused"
    );
    assert_eq!(
        count(CLOSES, 0),
        0,
        "and the close is a no-op: the view is going already"
    );
    assert_eq!(
        unsafe { vw_used() },
        0,
        "the slot is free and was never taken twice"
    );
    assert_eq!(count(CLOSED, 0), 1);
}

#[test]
fn closed_may_open_a_view_in_the_freed_slot_and_the_old_cookie_is_stale() {
    let _g = fresh();
    unsafe { vw_set_closed_reopens(0, 1) };
    let a = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    let old = unsafe { vw_cookie(slot(a)) };
    unsafe { vw_gone(slot(a)) };
    let b = unsafe { vw_reopened() };
    assert_ne!(b, 0);
    assert_eq!(slot(b), slot(a), "the reopened view took the slot");
    assert_ne!(
        unsafe { vw_cookie(slot(b)) },
        old,
        "the reuse count changed the cookie"
    );
    // a route with the old cookie is consumed and no module is called
    assert_eq!(unsafe { vw_route(old, NAMED, FLAG_UP) }, 1);
    assert_eq!(count(KEYS, 1), 0);
    assert_eq!(unsafe { vw_route(old, NAMED, PRESS) }, 1);
    assert_eq!(count(KEYS, 1), 0);
    // so is one for a slot outside the pool
    assert_eq!(unsafe { vw_route(99, NAMED, FLAG_UP) }, 1);
}

#[test]
fn a_view_closed_in_a_key_press_that_the_firmware_removes_before_the_release_is_left_alone() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_self(a) };
    unsafe { vw_set_key_mode(2) };
    unsafe { vw_set_key_down(1) };
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(slot(a), NAMED, PRESS) }, 1);
    assert_eq!(
        unsafe { vw_defer_pending() },
        1,
        "the close waits for the release"
    );
    unsafe { vw_set_key_mode(0) };
    // another close path removes the view first (the owner unload)
    unsafe { vw_gone(slot(a)) };
    assert_eq!(
        count(KEYS, 0),
        2,
        "the synthetic release reached the module once"
    );
    unsafe { vw_set_key_down(0) };
    for _ in 0..4 {
        unsafe { vw_defer_poll() };
    }
    assert_eq!(
        count(CLOSES, 0),
        0,
        "the late deferred close finds the slot free and the count changed"
    );
    assert_eq!(unsafe { vw_used() }, 0);
}

#[test]
fn an_owner_that_unloads_with_a_key_down_leaves_orphans_and_no_module_call() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    unsafe { vw_close_owner(1) };
    assert_eq!(unsafe { vw_receiver(NAMED) }, ORPHAN);
    unsafe { vw_gone(slot(a)) };
    assert_eq!(count(KEYS, 0), 1, "nothing of the module ran for the key");
    assert_eq!(unsafe { vw_walk(slot(a), NAMED, FLAG_UP) }, 1);
    assert_eq!(unsafe { vw_receiver(NAMED) }, 0);
}

#[test]
fn a_page_opened_over_a_held_key_hands_the_keys_release_back_to_the_stock_view() {
    let _g = fresh();
    unsafe { vw_ho_start() };
    const TRK: u32 = 60;
    const PAGE: u32 = 61;
    const NO: u32 = 21;
    const PLAY: u32 = 62;
    unsafe {
        vw_ho_event(TRK, PRESS);
        assert_eq!(vw_ho_state(0), 1, "the stock view enters on the TRK press");
        vw_ho_event(PAGE, PRESS);
        assert_eq!(vw_ho_state(2), 1, "the shortcut opened the page");
        vw_ho_event(PAGE, FLAG_UP);
        vw_ho_event(TRK, FLAG_UP);
        assert_eq!(
            vw_ho_state(0),
            0,
            "the TRK release reached the stock view under the page"
        );
        assert_eq!(vw_ho_state(2), 1, "the page is still open");
        vw_ho_event(NO, PRESS);
        vw_ho_event(NO, FLAG_UP);
        assert_eq!(vw_ho_state(2), 0, "NO closed the page");
        vw_ho_event(PLAY, PRESS);
        assert_eq!(
            vw_ho_state(1),
            0,
            "PLAY finds the stock screen as before: no dialog"
        );
        vw_ho_event(PLAY, FLAG_UP);
        for k in 0..64 {
            assert_eq!(vw_receiver(k), 0, "no key is left in the table");
        }
        vw_ho_end();
    }
}

#[test]
fn an_input_callback_hears_a_press_it_did_not_use_but_never_its_release() {
    let _g = fresh();
    let h = open(1, 0, 0);
    answers(0);
    assert_eq!(unsafe { vw_walk(slot(h), NAMED, PRESS) }, 0);
    assert_eq!(
        unsafe { vw_walk(slot(h), NAMED, FLAG_UP) },
        0,
        "the release goes to the stock walker"
    );
    assert_eq!(
        (unsafe { vw_input(0, CALLS) }, unsafe { vw_input(0, FLAGS) }),
        (1, 1),
        "one event, the press"
    );
}

// ---- what a module callback may do to the pool in the middle of an operation ----
// A callback runs a script (tests/c/views.c): a list of steps for the callback of a kind and a view tag (for `SC_PUSH`, of a slot).
type Step = (c_int, usize, c_int, u32); // op, a, tag of a new view, flags
const SC_KEY: c_int = 0;
const SC_INPUT: c_int = 1;
const SC_DRAW: c_int = 2;
const SC_CLOSED: c_int = 3;
const SC_PUSH: c_int = 4;
const OP_OPEN: c_int = 1;
const OP_CLOSE: c_int = 2;
const OP_CLOSE_OWNER: c_int = 3;
const OP_FAIL_PUSH: c_int = 4;
const OP_FW_DRAW: c_int = 5;
const OP_FW_KEY: c_int = 6;
const OP_FW_ENCODER: c_int = 7;
const OP_FW_GONE: c_int = 8;
// the kinds of the trace of what ran: callbacks of the module (with the tag of the view), calls to the firmware side and log events (with the slot)
const T_DRAW: u32 = 1;
const T_KEY: u32 = 2;
const T_INPUT: u32 = 3;
const T_CLOSED: u32 = 4;
const T_PUSH: u32 = 5;
const T_CLOSE: u32 = 6;
const T_OPENED: u32 = 7;
const T_GONE: u32 = 8;

fn script(kind: c_int, tag: c_int, steps: &[Step]) {
    for (i, s) in steps.iter().enumerate() {
        unsafe { vw_script(kind, tag, i as c_int, s.0, s.1, s.2, s.3) };
    }
}
fn open_step(owner: usize, tag: c_int) -> Step {
    (OP_OPEN, owner, tag, 0)
}
fn close_step(h: usize) -> Step {
    (OP_CLOSE, h, 0, 0)
}
fn unload_step(owner: usize) -> Step {
    (OP_CLOSE_OWNER, owner, 0, 0)
}
/// What the steps that give a result gave since the last `clear_trace`.
fn results() -> Vec<usize> {
    (0..unsafe { vw_script_results() })
        .map(|i| unsafe { vw_script_result(i) })
        .collect()
}
fn clear_trace() {
    unsafe { vw_trace_clear() };
}
fn trace() -> Vec<(u32, u32)> {
    (0..unsafe { vw_trace_len() })
        .map(|i| {
            let t = unsafe { vw_trace(i) };
            (t >> 8, t & 0xff)
        })
        .collect()
}
/// The handle of the `count`-th use of `slot`.
fn handle(count: usize, slot: u32) -> usize {
    count << 8 | (slot as usize + 1)
}
fn fw_view(slot: u32) -> u32 {
    0x1000 + slot
}

#[test]
fn an_owner_that_unloads_in_its_key_on_a_press_gets_no_further_call() {
    let _g = fresh();
    let h = open(1, 0, 0);
    let s = slot(h);
    unsafe { vw_set_key_result(1) };
    script(SC_KEY, 0, &[unload_step(1)]);
    clear_trace();
    assert_eq!(
        unsafe { vw_walk(s, NAMED, PRESS) },
        1,
        "the key answer is used"
    );
    assert_eq!(results(), [1], "the view was closed");
    assert_eq!((count(KEYS, 0), count(CLOSES, 0)), (1, 1));
    assert_eq!(unsafe { vw_closed_view(0) }, fw_view(s));
    assert_eq!(
        unsafe { vw_used() },
        1,
        "it stays until the firmware removes it"
    );
    // the press is claimed after the unload: its entry names the closing view
    assert_eq!(unsafe { vw_receiver(NAMED) }, routed(h));
    assert_eq!(unsafe { vw_walk(s, NAMED, FLAG_UP) }, 1);
    assert_eq!(unsafe { vw_receiver(NAMED) }, 0);
    assert_eq!(
        unsafe { vw_walk(s, code_of(keys::TRIG1), PRESS) },
        1,
        "a closing view stops a TRIG without a call"
    );
    unsafe { vw_gone(s) };
    assert_eq!(
        (count(KEYS, 0), count(CLOSED, 0), unsafe { vw_used() }),
        (1, 0, 0)
    );
    assert_eq!(
        unsafe { vw_receiver(code_of(keys::TRIG1)) },
        NOBODY,
        "the closing view took it for nobody"
    );
    assert_eq!(unsafe { vw_walk(s, code_of(keys::TRIG1), FLAG_UP) }, 1);
    assert_eq!(unsafe { vw_walk(s, NAMED, PRESS) }, 0, "the slot is free");
    assert_eq!(count(KEYS, 0), 1);
    assert_eq!(trace(), [(T_KEY, 0), (T_CLOSE, s), (T_GONE, s)]);
    assert_eq!(events(), [(VIEW_OPENED, 1, 0, s), (VIEW_CLOSED, 1, s, 0)]);
}

/// The firmware calls `closed` with the copy it took before the synthetic up: the unload in that up does not stop it.
#[test]
fn an_owner_that_unloads_in_the_synthetic_up_of_its_closing_view_still_gets_closed() {
    let _g = fresh();
    let h = open(1, 0, 0);
    let s = slot(h);
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(s, NAMED, PRESS) }, 1);
    script(SC_KEY, 0, &[unload_step(1)]);
    clear_trace();
    unsafe { vw_close(h) };
    unsafe { vw_gone(s) };
    assert_eq!(
        results(),
        [0],
        "the view was closing already: nothing to close"
    );
    assert_eq!(count(KEYS, 0), 2, "the press and the synthetic up");
    assert_eq!(
        unsafe { vw_last_flags(0) },
        0,
        "a made-up release has no bit: it is not a tap"
    );
    assert_eq!(count(CLOSES, 0), 1);
    assert_eq!(
        count(CLOSED, 0),
        1,
        "closed runs: gone took it before the up"
    );
    assert_eq!(unsafe { vw_used() }, 0);
    assert_eq!(
        trace(),
        [(T_CLOSE, s), (T_GONE, s), (T_KEY, 0), (T_CLOSED, 0)]
    );
    assert_eq!(unsafe { vw_receiver(NAMED) }, ORPHAN);
    assert_eq!(unsafe { vw_walk(s, NAMED, FLAG_UP) }, 1);
    assert_eq!(unsafe { vw_walk(s, NAMED, PRESS) }, 0);
    assert_eq!((count(KEYS, 0), count(CLOSED, 0)), (2, 1));
}

#[test]
fn an_owner_that_unloads_in_its_closed_closes_its_other_views_and_calls_nothing_of_them() {
    let _g = fresh();
    let a = open(1, 0, 0);
    let b = open(1, 0, 1);
    let c = open(2, 0, 2);
    script(SC_CLOSED, 0, &[unload_step(1)]);
    clear_trace();
    unsafe { vw_gone(slot(a)) };
    assert_eq!(results(), [1], "only b: a is free already");
    assert_eq!(count(CLOSED, 0), 1);
    assert_eq!(count(CLOSES, 0), 1);
    assert_eq!(unsafe { vw_closed_view(0) }, fw_view(slot(b)));
    assert_eq!(
        trace(),
        [(T_GONE, slot(a)), (T_CLOSED, 0), (T_CLOSE, slot(b))]
    );
    assert_eq!(unsafe { vw_used() }, 2);
    unsafe { vw_gone(slot(b)) };
    assert_eq!(count(CLOSED, 1), 0, "its callbacks were dropped");
    assert_eq!(unsafe { vw_used() }, 1);
    unsafe { vw_draw(slot(c)) };
    assert_eq!(count(DRAWS, 2), 1, "the other owner is untouched");
    assert_eq!(
        events(),
        [
            (VIEW_OPENED, 1, 0, slot(a)),
            (VIEW_OPENED, 1, 0, slot(b)),
            (VIEW_OPENED, 2, 0, slot(c)),
            (VIEW_CLOSED, 1, slot(a), 0),
            (VIEW_CLOSED, 1, slot(b), 0)
        ]
    );
}

#[test]
fn an_owner_that_unloads_in_its_draw_is_drawn_no_more() {
    let _g = fresh();
    let a = open(1, 0, 0);
    let b = open(2, 0, 1);
    script(SC_DRAW, 0, &[unload_step(1)]);
    clear_trace();
    unsafe { vw_draw(slot(a)) };
    assert_eq!(results(), [1]);
    assert_eq!((count(DRAWS, 0), count(CLOSES, 0)), (1, 1));
    assert_eq!(trace(), [(T_DRAW, 0), (T_CLOSE, slot(a))]);
    unsafe { vw_draw(slot(a)) };
    assert_eq!(count(DRAWS, 0), 1, "closing: not drawn");
    unsafe { vw_poll(0, 1500) };
    assert_eq!(count(INVALIDATES, 0), 1, "only b is asked to redraw");
    unsafe { vw_gone(slot(a)) };
    assert_eq!((count(CLOSED, 0), unsafe { vw_used() }), (0, 1));
    unsafe { vw_draw(slot(b)) };
    assert_eq!(count(DRAWS, 1), 1);
}

#[test]
fn closed_that_opens_a_view_in_a_full_pool_gets_the_slot_with_a_new_count() {
    let _g = fresh();
    let hs: Vec<usize> = (0..VIEWS).map(|i| open(1, 0, i as c_int)).collect();
    let (old, s) = (hs[0], slot(hs[0]));
    script(SC_CLOSED, 0, &[open_step(1, 6)]);
    unsafe { vw_close(old) };
    assert_eq!(open(1, 0, 7), 0, "full while the old view is closing");
    clear_trace();
    unsafe { vw_gone(s) };
    let new = results()[0];
    assert_eq!(results().len(), 1);
    assert_eq!(
        new,
        handle(2, s),
        "the slot of the old view, the next count"
    );
    assert_eq!(unsafe { vw_used() }, VIEWS as u32);
    assert_eq!(count(PUSHES, 0), 5);
    assert_eq!(
        trace(),
        [(T_GONE, s), (T_CLOSED, 0), (T_PUSH, s), (T_OPENED, s)]
    );
    unsafe { vw_close(old) };
    assert_eq!(count(CLOSES, 0), 1, "the old handle does nothing now");
    unsafe { vw_draw(s) };
    assert_eq!((count(DRAWS, 6), count(DRAWS, 0)), (1, 0));
    unsafe { vw_close(new) };
    assert_eq!(count(CLOSES, 0), 2);
    assert_eq!(unsafe { vw_closed_view(1) }, fw_view(s));
    assert_eq!(
        events()[4..],
        [(VIEW_CLOSED, 1, s, 0), (VIEW_OPENED, 1, 0, s)]
    );
}

#[test]
fn closed_that_closes_another_view_and_its_own_old_handle() {
    let _g = fresh();
    let a = open(1, 0, 0);
    let b = open(1, 0, 1);
    script(SC_CLOSED, 0, &[close_step(b), close_step(a)]);
    clear_trace();
    unsafe { vw_gone(slot(a)) };
    assert_eq!(
        count(CLOSES, 0),
        1,
        "b only: a is free, its handle is no-op"
    );
    assert_eq!(unsafe { vw_closed_view(0) }, fw_view(slot(b)));
    assert_eq!(
        trace(),
        [(T_GONE, slot(a)), (T_CLOSED, 0), (T_CLOSE, slot(b))]
    );
    assert_eq!((unsafe { vw_used() }, count(CLOSED, 1)), (1, 0));
    unsafe { vw_gone(slot(b)) };
    assert_eq!((unsafe { vw_used() }, count(CLOSED, 1)), (0, 1));
    assert_eq!(count(CLOSED, 0), 1);
}

#[test]
fn an_input_callback_that_closes_its_view_and_opens_another_on_a_turn_does_it_at_once() {
    let _g = fresh();
    let a = open(1, 0, 0);
    answers(0);
    script(SC_INPUT, 0, &[close_step(a), open_step(1, 3)]);
    clear_trace();
    assert_eq!(unsafe { vw_encoder(slot(a), 2, 1, 0) }, 1);
    assert_eq!(results(), [handle(1, 1)], "the next slot: a's is closing");
    assert_eq!(
        trace(),
        [(T_INPUT, 0), (T_CLOSE, 0), (T_PUSH, 1), (T_OPENED, 1)]
    );
    assert_eq!((count(CLOSES, 0), count(PUSHES, 0)), (1, 2));
    assert_eq!(unsafe { vw_used() }, 2);
    assert_eq!(
        unsafe { vw_encoder(slot(a), 2, 1, 0) },
        1,
        "closing: taken without a call"
    );
    assert_eq!(unsafe { vw_input(0, CALLS) }, 1);
    unsafe { vw_draw(1) };
    assert_eq!(count(DRAWS, 3), 1);
    assert_eq!(events(), [(VIEW_OPENED, 1, 0, 0), (VIEW_OPENED, 1, 0, 1)]);
}

#[test]
fn a_synthetic_up_refuses_every_open_and_the_pool_opens_again_after_it() {
    let _g = fresh();
    let h = open(1, 0, 0);
    let s = slot(h);
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(s, NAMED, PRESS) }, 1);
    assert_eq!(unsafe { vw_walk(s, NAMED + 1, PRESS) }, 1);
    // each synthetic up that the view gets tries to open a view and to close the view itself
    script(SC_KEY, 0, &[open_step(1, 5), close_step(h)]);
    clear_trace();
    unsafe { vw_gone(s) };
    assert_eq!(count(KEYS, 0), 4, "two presses and two synthetic ups");
    assert_eq!(results(), [0, 0], "both opens refused");
    assert_eq!((count(CLOSES, 0), count(CLOSED, 0)), (0, 1));
    assert_eq!(
        unsafe { vw_poll_starts() },
        1,
        "the refusal came before the firmware was asked"
    );
    assert_eq!(unsafe { vw_used() }, 0);
    assert_eq!(
        trace(),
        [(T_GONE, s), (T_KEY, 0), (T_KEY, 0), (T_CLOSED, 0)]
    );
    let n = open(1, 0, 5);
    assert_eq!(n, handle(2, s), "the same slot, and not taken before");
    assert_eq!((count(PUSHES, 0), unsafe { vw_used() }), (2, 1));
}

#[test]
fn a_deferred_push_that_fails_frees_the_slot_for_the_open_in_its_closed() {
    let _g = fresh();
    let a = open(1, 0, 0);
    script(SC_CLOSED, 5, &[(OP_FAIL_PUSH, 0, 0, 0), open_step(1, 6)]);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    let b = unsafe { vw_opened() };
    assert_eq!(b, handle(1, 1));
    unsafe { vw_set_key_mode(0) };
    unsafe { vw_fail_push(1) };
    assert_eq!(unsafe { vw_walk(slot(a), NAMED, RELEASE) }, 1);
    clear_trace();
    unsafe { vw_defer_poll() };
    assert_eq!(count(CLOSED, 5), 1, "once");
    assert_eq!(
        results(),
        [handle(2, 1)],
        "the slot of the failed push, a new count"
    );
    assert_eq!(
        trace(),
        [(T_PUSH, 1), (T_CLOSED, 5), (T_PUSH, 1), (T_OPENED, 1)]
    );
    assert_eq!((count(PUSHES, 0), unsafe { vw_used() }), (3, 2));
    unsafe { vw_close(b) };
    assert_eq!(count(CLOSES, 0), 0, "the handle of the failed view is dead");
    unsafe { vw_draw(1) };
    assert_eq!(count(DRAWS, 6), 1);
    assert_eq!(unsafe { vw_defer_pending() }, 0);
    assert_eq!(events(), [(VIEW_OPENED, 1, 0, 0), (VIEW_OPENED, 1, 0, 1)]);
}

#[test]
fn a_full_defer_queue_refuses_the_open_and_takes_no_slot_and_a_close_is_at_once() {
    let _g = fresh();
    let a = open(1, 0, 0);
    script(SC_KEY, 0, &[open_step(1, 5), close_step(a)]);
    unsafe { vw_defer_fill(4) };
    assert_eq!(unsafe { vw_defer_pending() }, 4);
    clear_trace();
    assert_eq!(unsafe { vw_walk(slot(a), NAMED, PRESS) }, 0);
    assert_eq!(results(), [0], "the open is refused");
    assert_eq!(unsafe { vw_used() }, 1, "its slot is free");
    assert_eq!(count(CLOSES, 0), 1, "the close happened in the press");
    assert_eq!(trace(), [(T_KEY, 0), (T_CLOSE, 0)]);
    assert_eq!(unsafe { vw_defer_pending() }, 4);
    assert_eq!(
        unsafe { vw_receiver(NAMED) },
        FIRMWARE,
        "nothing was queued: the press is not claimed, so it is the stock firmware's"
    );
    // the refused open used a count of its slot
    assert_eq!(open(1, 0, 6), handle(2, 1));
    assert_eq!(count(PUSHES, 0), 2);
}

#[test]
fn the_firmware_calls_a_slot_that_is_still_being_pushed_and_it_answers_nothing() {
    let _g = fresh();
    script(
        SC_PUSH,
        0,
        &[
            (OP_FW_DRAW, 0, 0, 0),
            (OP_FW_KEY, 0, 0, PRESS),
            (OP_FW_ENCODER, 0, 0, 0),
        ],
    );
    clear_trace();
    let h = open(1, 0, 0);
    assert_eq!(h, handle(1, 0));
    assert_eq!(results(), [0, 0], "key and turn: not used");
    assert_eq!((count(DRAWS, 0), count(KEYS, 0)), (0, 0));
    assert_eq!(trace(), [(T_PUSH, 0), (T_OPENED, 0)]);
    assert_eq!(events().len(), 1);
    unsafe { vw_draw(0) };
    assert_eq!(count(DRAWS, 0), 1, "open now");
}

/// The firmware removes the view while its push has not returned: `closed` runs before the caller has the handle, and the push then
/// opens the slot again, with no callbacks and no owner.
#[test]
fn a_slot_that_is_gone_while_its_push_runs_ends_up_open_without_callbacks() {
    let _g = fresh();
    script(SC_PUSH, 0, &[(OP_FW_GONE, 0, 0, 0)]);
    clear_trace();
    let h = open(1, 0, 0);
    assert_eq!(h, handle(1, 0));
    assert_eq!(count(CLOSED, 0), 1, "before the open returned");
    assert_eq!(
        trace(),
        [(T_PUSH, 0), (T_GONE, 0), (T_CLOSED, 0), (T_OPENED, 0)]
    );
    assert_eq!(
        events(),
        [(VIEW_CLOSED, 1, 0, 0), (VIEW_OPENED, 0, 0, 0)],
        "opened: owner 0, flags 0"
    );
    assert_eq!(unsafe { vw_used() }, 1);
    unsafe { vw_draw(0) };
    assert_eq!(count(DRAWS, 0), 0, "no callbacks any more");
    unsafe { vw_close(h) };
    assert_eq!(
        (count(CLOSES, 0), unsafe { vw_closed_view(0) }),
        (1, fw_view(0))
    );
    unsafe { vw_gone(0) };
    assert_eq!((unsafe { vw_used() }, count(CLOSED, 0)), (0, 1));
    assert_eq!(events()[2], (VIEW_CLOSED, 0, 0, 0));
}

#[test]
fn a_slot_number_at_the_edge_of_the_pool_or_beyond_it_is_ignored() {
    let _g = fresh();
    open(1, 0, 0);
    answers(1);
    for s in [VIEWS as u32, u32::MAX] {
        unsafe {
            vw_draw(s);
            vw_gone(s);
            assert_eq!(vw_walk(s, NAMED, PRESS), 0);
            assert_eq!(vw_encoder(s, 0, 1, 0), 0);
        }
    }
    for cookie in [VIEWS as u32, 0xff] {
        assert_eq!(unsafe { vw_route(cookie, NAMED, FLAG_UP) }, 1);
    }
    assert_eq!(
        (
            unsafe { vw_used() },
            count(DRAWS, 0),
            count(KEYS, 0),
            unsafe { vw_input(0, CALLS) }
        ),
        (1, 0, 0, 0)
    );
    assert_eq!(events().len(), 1);
}

#[test]
fn the_count_of_a_slot_wraps_from_0xffff_to_1_and_never_gives_0() {
    let _g = fresh();
    let first = open(1, 0, 0);
    assert_eq!(first, handle(1, 0));
    let mut h = first;
    for _ in 1..0xffff {
        unsafe { vw_close(h) };
        unsafe { vw_gone(0) };
        h = open(1, 0, 0);
        assert_ne!(h, 0);
    }
    assert_eq!(h, handle(0xffff, 0));
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(0, NAMED, PRESS) }, 1);
    let last = unsafe { vw_cookie(0) };
    unsafe { vw_close(h) };
    unsafe { vw_gone(0) };
    let w = open(1, 0, 0);
    assert_eq!(w, handle(1, 0), "1 follows 0xffff");
    let keys = count(KEYS, 0);
    assert_eq!(unsafe { vw_route(last, NAMED, FLAG_UP) }, 1);
    assert_eq!(count(KEYS, 0), keys, "the cookie of count 0xffff is stale");
    assert_eq!(unsafe { vw_walk(0, NAMED, PRESS) }, 1);
    let current = unsafe { vw_cookie(0) };
    assert_eq!(unsafe { vw_route(current, NAMED, FLAG_UP) }, 1);
    assert_eq!(
        count(KEYS, 0),
        keys + 2,
        "the cookie of count 1 reaches the view"
    );
    assert_eq!(
        w, first,
        "so the handle of the first use names the view again"
    );
    let closes = count(CLOSES, 0);
    unsafe { vw_close(h) };
    assert_eq!(
        count(CLOSES, 0),
        closes,
        "the handle of count 0xffff is dead"
    );
    assert_eq!(unsafe { vw_used() }, 1);
}

/// A view is its owner's `id`: the same owner opening the same `id` again gets the open view, and nothing else is pushed.
#[test]
fn opening_the_id_of_an_open_view_gives_that_view() {
    let _g = fresh();
    let h = unsafe { vw_open_id(1, 0, 0, 1) };
    assert_ne!(h, 0);
    assert_eq!(unsafe { vw_open_id(1, 0, 0, 1) }, h);
    assert_eq!(unsafe { vw_status() }, 0);
    assert_eq!(count(PUSHES, 0), 1, "the second open pushed nothing");
    assert_eq!(unsafe { vw_used() }, 1);
    // and it stays one view when the first push was waiting for a key release (a press that opened it)
    unsafe { vw_close(h) };
    unsafe { vw_gone(slot(h)) };
    assert_ne!(
        unsafe { vw_open_id(1, 0, 0, 1) },
        0,
        "the id is free again after the close"
    );
}

#[test]
fn another_owner_or_another_id_gets_its_own_view() {
    let _g = fresh();
    let a = unsafe { vw_open_id(1, 0, 0, 1) };
    let other_owner = unsafe { vw_open_id(2, 0, 1, 1) };
    let other_id = unsafe { vw_open_id(1, 0, 2, 2) };
    assert!(a != other_owner && a != other_id && other_owner != other_id);
    assert_eq!(unsafe { vw_used() }, 3);
}

#[test]
fn a_closing_view_does_not_count_as_the_open_one() {
    let _g = fresh();
    let h = unsafe { vw_open_id(1, 0, 0, 1) };
    unsafe { vw_close(h) };
    let again = unsafe { vw_open_id(1, 0, 1, 1) };
    assert!(
        again != 0 && again != h,
        "a new view while the old one is still on the stack"
    );
    assert_eq!(unsafe { vw_used() }, 2);
}

#[test]
fn a_view_with_no_id_is_refused_and_a_full_pool_says_busy() {
    let _g = fresh();
    assert_eq!(unsafe { vw_open_no_id() }, 0);
    assert_eq!(unsafe { vw_status() }, dkrt_sdk::E_CONTRACT);
    assert_eq!(unsafe { vw_used() }, 0);
    for id in 0..VIEWS as c_int {
        assert_ne!(unsafe { vw_open_id(1, 0, 0, id) }, 0);
    }
    assert_eq!(unsafe { vw_open_id(1, 0, 0, 20) }, 0);
    assert_eq!(unsafe { vw_status() }, dkrt_sdk::E_BUSY);
}

#[test]
fn a_toggle_closes_the_open_view_and_opens_a_closed_one() {
    let _g = fresh();
    let h = unsafe { vw_toggle(1, 0, 1) };
    assert_ne!(h, 0, "it opened");
    assert_eq!(unsafe { vw_toggle(1, 0, 1) }, 0, "it closed");
    assert_eq!((count(CLOSES, 0), unsafe { vw_status() }), (1, 0));
    unsafe { vw_gone(slot(h)) };
    assert_ne!(
        unsafe { vw_toggle(1, 0, 1) },
        0,
        "it opens again once the firmware removed the view"
    );
    assert_ne!(
        unsafe { vw_toggle(2, 0, 1) },
        0,
        "another owner's view of that id is its own"
    );
    assert_eq!(unsafe { vw_used() }, 2);
}

/// The page's own timer: it runs while the view is open, as its owner, one period apart, on the pass clock (which may wrap).
#[test]
fn a_page_timer_runs_while_the_view_is_open_as_its_owner() {
    let _g = fresh();
    let h = unsafe { vw_open_tick(3, 0, 100) };
    assert_ne!(h, 0);
    unsafe { rt_set_source(9) };
    unsafe { vw_poll(5000, 1000) }; // the first pass starts the period
    unsafe { vw_poll(5099, 1000) };
    assert_eq!(unsafe { vw_ticks(0) }, 0, "a period is not over");
    unsafe { vw_poll(5100, 1000) };
    assert_eq!(unsafe { vw_ticks(0) }, 1);
    assert_eq!(unsafe { vw_tick_source(0) }, 3, "as the owner");
    assert_eq!(unsafe { rt_source() }, 9, "and the earlier source is back");
    unsafe { vw_poll(5150, 1000) };
    unsafe { vw_poll(5200, 1000) };
    assert_eq!(unsafe { vw_ticks(0) }, 2);
    // a period of 100 ms on a clock of 1500 a second is 150 units
    unsafe { vw_poll(5200 + 149, 1500) };
    assert_eq!(unsafe { vw_ticks(0) }, 2);
    unsafe { vw_poll(5200 + 150, 1500) };
    assert_eq!(unsafe { vw_ticks(0) }, 3);
}

#[test]
fn a_page_timer_follows_a_clock_that_wraps() {
    let _g = fresh();
    unsafe { vw_open_tick(1, 0, 100) };
    unsafe { vw_poll(u32::MAX - 49, 1000) };
    unsafe { vw_poll(49, 1000) }; // 99 units later
    assert_eq!(unsafe { vw_ticks(0) }, 0);
    unsafe { vw_poll(50, 1000) };
    assert_eq!(unsafe { vw_ticks(0) }, 1);
}

#[test]
fn a_page_timer_stops_when_the_view_closes_or_its_owner_unloads() {
    let _g = fresh();
    let closing = unsafe { vw_open_tick(1, 0, 10) };
    let unloaded = unsafe { vw_open_tick(2, 1, 10) };
    unsafe { vw_poll(0, 1000) };
    unsafe { vw_poll(10, 1000) };
    assert_eq!((unsafe { vw_ticks(0) }, unsafe { vw_ticks(1) }), (1, 1));
    unsafe { vw_close(closing) };
    unsafe { vw_close_owner(2) };
    unsafe { vw_poll(20, 1000) };
    unsafe { vw_poll(30, 1000) };
    assert_eq!(
        (unsafe { vw_ticks(0) }, unsafe { vw_ticks(1) }),
        (1, 1),
        "neither a closing view nor a view of an unloaded module is ticked"
    );
    unsafe { vw_gone(slot(closing)) };
    unsafe { vw_gone(slot(unloaded)) };
    unsafe { vw_poll(40, 1000) };
    assert_eq!((unsafe { vw_ticks(0) }, unsafe { vw_ticks(1) }), (1, 1));
}

/// core/ui clears the canvas of a full-screen page before `draw` and leaves an overlay's alone: the pool says which a slot is.
#[test]
fn only_a_full_screen_view_is_cleared_before_draw() {
    let _g = fresh();
    let full = open(1, 0, 0);
    let overlay = open(1, OVERLAY, 1);
    assert_eq!(
        unsafe { (vw_is_overlay(slot(full)), vw_is_overlay(slot(overlay))) },
        (0, 1)
    );
    assert_eq!(unsafe { vw_is_overlay(3) }, 0, "a slot that is not in use");
}

#[test]
fn a_tick_with_no_period_is_refused() {
    let _g = fresh();
    assert_eq!(unsafe { vw_open_tick(1, 0, 0) }, 0);
    assert_eq!(unsafe { vw_status() }, dkrt_sdk::E_CONTRACT);
    assert_eq!(unsafe { vw_used() }, 0);
}

#[test]
fn a_size_other_than_the_one_the_runtime_knows_is_refused() {
    let _g = fresh();
    assert_eq!(unsafe { vw_open_size(0, -1) }, 0, "smaller than version 1");
    assert_eq!(unsafe { vw_status() }, dkrt_sdk::E_CONTRACT);
    assert_eq!(
        unsafe { vw_open_size(1, 4) },
        0,
        "larger than this runtime knows"
    );
    assert_eq!(unsafe { vw_status() }, dkrt_sdk::E_CONTRACT);
    assert_eq!(unsafe { vw_used() }, 0);
    assert_ne!(unsafe { vw_open_size(0, 0) }, 0, "the size of version 1");
}

#[test]
fn a_pool_before_init_is_not_ready_and_every_verb_does_nothing() {
    use dkrt_ui_views::{ViewDesc, ViewPool};
    use std::ffi::c_void;
    extern "C" {
        fn ui_views_ready(p: *const c_void) -> i32;
        fn ui_views_open(
            p: *const c_void,
            owner: usize,
            desc: *const ViewDesc,
            handle: *mut usize,
        ) -> i32;
        fn ui_views_close(p: *const c_void, handle: usize);
        fn ui_views_close_owner(p: *const c_void, owner: usize) -> u32;
        fn ui_views_draw(p: *const c_void, slot: u32, canvas: *const c_void);
        fn ui_views_key(p: *const c_void, slot: u32, code: u32, flags: u32) -> i32;
        fn ui_views_route(p: *const c_void, cookie: u32, code: u32, flags: u32) -> i32;
        fn ui_views_encoder(
            p: *const c_void,
            slot: u32,
            encoder: u32,
            delta: i32,
            coarse: u32,
        ) -> i32;
        fn ui_views_gone(p: *const c_void, slot: u32);
        fn ui_views_poll(p: *const c_void, now: u32, per_s: u32);
        fn ui_views_used(p: *const c_void) -> u32;
    }
    let pool = ViewPool::new();
    let p: *const c_void = std::ptr::from_ref(&pool).cast();
    unsafe {
        assert_eq!(ui_views_ready(p), 0);
        let mut handle = 7;
        assert_ne!(ui_views_open(p, 1, &ViewDesc::EMPTY, &mut handle), 0);
        assert_eq!(handle, 0);
        ui_views_close(p, 1);
        assert_eq!(ui_views_close_owner(p, 1), 0);
        ui_views_draw(p, 0, std::ptr::null());
        assert_eq!(ui_views_key(p, 0, NAMED, PRESS), 0);
        assert_eq!(ui_views_route(p, 0, NAMED, FLAG_UP), 1);
        assert_eq!(ui_views_encoder(p, 0, 0, 1, 0), 0);
        ui_views_gone(p, 0);
        ui_views_poll(p, 0, 1500);
        assert_eq!(ui_views_used(p), 0);
    }
}

#[test]
fn a_pool_is_ready_after_init() {
    let _g = fresh();
    assert_eq!(unsafe { vw_ready() }, 1);
}

#[test]
fn a_second_init_frees_every_slot() {
    let _g = fresh();
    for i in 0..VIEWS {
        assert_ne!(open(1, 0, i as c_int), 0, "slot {i}");
    }
    assert_eq!(unsafe { vw_used() }, VIEWS as u32);
    unsafe { vw_reinit() };
    assert_eq!(unsafe { vw_used() }, 0);
    assert_ne!(open(1, 0, 0), 0, "a slot can be taken again");
}

// ---- the key default of a full-screen view (docs/design/design-system.md section 15) ----
use dkrt_sdk::keys;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Default {
    /// taken and claimed for nobody: nothing below sees it
    Stop,
    /// the view is asked to close at once, and the key is taken and claimed for nobody: the stock screen below gets neither press nor release
    CloseStop,
    /// the view is asked to close at once, and the press goes on: the stock screen gets press and release
    ClosePass,
    /// goes on to the views below
    Pass,
}

/// The default of every logical key, written out: one row per key of sdk/decl/keys.toml, in its order.
const KEY_DEFAULTS: [(u32, Default); 49] = [
    (keys::PAGE_TRIG, Default::ClosePass),
    (keys::SRC, Default::ClosePass),
    (keys::FLTR, Default::ClosePass),
    (keys::AMP, Default::ClosePass),
    (keys::FX, Default::ClosePass),
    (keys::MOD, Default::ClosePass),
    (keys::PRESET, Default::Pass),
    (keys::SETTINGS, Default::ClosePass),
    (keys::TEMPO, Default::Pass),
    (keys::YES, Default::Stop),
    (keys::UP, Default::Stop),
    (keys::NO, Default::CloseStop),
    (keys::LEFT, Default::Stop),
    (keys::DOWN, Default::Stop),
    (keys::RIGHT, Default::Stop),
    (keys::TRK, Default::Pass),
    (keys::FUNC, Default::Pass),
    (keys::KEYBOARD, Default::Pass),
    (keys::RECORD, Default::Pass),
    (keys::PLAY, Default::Pass),
    (keys::STOP, Default::Pass),
    (keys::PAGE, Default::Pass),
    (keys::PTN, Default::Pass),
    (keys::SONG, Default::Pass),
    (keys::TRIG1, Default::Stop),
    (keys::TRIG2, Default::Stop),
    (keys::TRIG3, Default::Stop),
    (keys::TRIG4, Default::Stop),
    (keys::TRIG5, Default::Stop),
    (keys::TRIG6, Default::Stop),
    (keys::TRIG7, Default::Stop),
    (keys::TRIG8, Default::Stop),
    (keys::TRIG9, Default::Stop),
    (keys::TRIG10, Default::Stop),
    (keys::TRIG11, Default::Stop),
    (keys::TRIG12, Default::Stop),
    (keys::TRIG13, Default::Stop),
    (keys::TRIG14, Default::Stop),
    (keys::TRIG15, Default::Stop),
    (keys::TRIG16, Default::Stop),
    (keys::ENC1, Default::Stop),
    (keys::ENC2, Default::Stop),
    (keys::ENC3, Default::Stop),
    (keys::ENC4, Default::Stop),
    (keys::ENC5, Default::Stop),
    (keys::ENC6, Default::Stop),
    (keys::ENC7, Default::Stop),
    (keys::ENC8, Default::Stop),
    (keys::LEVEL_PUSH, Default::Stop),
];

/// The panel code of a logical key in tests/c/views.c.
fn code_of(key: u32) -> u32 {
    key + 9
}

/// What a press of `key` does on a full-screen view that does not use it: the walk answer, the closes asked, and the receiver of the key.
fn observed(key: u32, with_key: bool) -> Default {
    let h = unsafe { vw_open(1, 0, 0, c_int::from(with_key), 1) };
    unsafe { vw_set_key_result(0) };
    let code = code_of(key);
    let taken = unsafe { vw_walk(slot(h), code, PRESS) } == 1;
    let closes = count(CLOSES, 0);
    let receiver = unsafe { vw_receiver(code) };
    let seen = match (taken, closes) {
        (true, 0) => {
            assert_eq!(receiver, NOBODY, "key {key}: a stop is claimed for nobody");
            Default::Stop
        }
        (true, 1) => {
            assert_eq!(receiver, NOBODY, "key {key}: close and stop claims nobody");
            Default::CloseStop
        }
        (false, 1) => {
            assert_eq!(
                receiver, FIRMWARE,
                "key {key}: a close-and-pass is not claimed"
            );
            Default::ClosePass
        }
        (false, 0) => {
            assert_eq!(receiver, FIRMWARE, "key {key}: a pass is not claimed");
            Default::Pass
        }
        other => panic!("key {key}: {other:?} is no default"),
    };
    // the release has the receiver of the press
    let release_taken = unsafe { vw_walk(slot(h), code, FLAG_UP) } == 1;
    assert_eq!(
        release_taken,
        matches!(seen, Default::Stop | Default::CloseStop),
        "key {key}: release"
    );
    assert_eq!(unsafe { vw_receiver(code) }, 0, "key {key}: table is clear");
    seen
}

#[test]
fn every_logical_key_has_the_default_of_the_table_with_or_without_a_key_callback() {
    for with_key in [true, false] {
        for (key, want) in KEY_DEFAULTS {
            let _g = fresh();
            assert_eq!(
                observed(key, with_key),
                want,
                "key {key}, key callback {with_key}"
            );
        }
    }
    let numbers: Vec<u32> = KEY_DEFAULTS.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        numbers,
        (1..=49).collect::<Vec<u32>>(),
        "every key of the SDK has a row"
    );
}

#[test]
fn an_overlay_has_no_key_default() {
    let _g = fresh();
    let h = open(1, OVERLAY, 0);
    for key in [keys::TRIG1, keys::UP, keys::PAGE_TRIG, keys::SETTINGS] {
        assert_eq!(unsafe { vw_walk(slot(h), code_of(key), PRESS) }, 0);
    }
    assert_eq!(count(CLOSES, 0), 0, "a page key does not close an overlay");
}

#[test]
fn a_key_the_module_uses_is_not_given_the_default() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    for key in [keys::PAGE_TRIG, keys::SETTINGS, keys::PLAY, keys::TRIG1] {
        assert_eq!(unsafe { vw_walk(slot(h), code_of(key), PRESS) }, 1);
        assert_eq!(unsafe { vw_walk(slot(h), code_of(key), FLAG_UP) }, 1);
    }
    assert_eq!(count(CLOSES, 0), 0, "the module used the page keys");
    assert_eq!(
        count(KEYS, 0),
        8,
        "press and release of each reached the module"
    );
}

#[test]
fn a_stop_key_the_module_does_not_use_reaches_its_callback_as_a_press_only_and_is_claimed_for_nobody(
) {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    let code = code_of(keys::TRIG5);
    assert_eq!(unsafe { vw_walk(slot(h), code, PRESS) }, 1);
    assert_eq!(count(KEYS, 0), 1, "the module saw the press");
    assert_eq!(
        unsafe { vw_receiver(code) },
        NOBODY,
        "claimed, for no view: a view hears only the release of a press it took"
    );
}

#[test]
fn the_repeats_and_release_of_a_stopped_key_reach_neither_the_module_nor_the_firmware() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    let code = code_of(keys::TRIG5);
    assert_eq!(unsafe { vw_walk(slot(h), code, PRESS) }, 1);
    assert_eq!(unsafe { vw_walk(slot(h), code, 0x09) }, 1, "repeat");
    assert_eq!(unsafe { vw_walk(slot(h), code, 0x09) }, 1, "repeat");
    assert_eq!(
        unsafe { vw_walk(slot(h), code, FLAG_UP) },
        1,
        "the release is consumed: the firmware does not get it either"
    );
    assert_eq!(count(KEYS, 0), 1, "the module heard the press only");
    assert_eq!(unsafe { vw_receiver(code) }, 0);
    assert_eq!(unsafe { vw_counter(KC_ORPHAN) }, 0);
}

#[test]
fn closing_the_view_makes_no_synthetic_up_for_a_stopped_key() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    let code = code_of(keys::TRIG5);
    unsafe { vw_walk(slot(h), code, PRESS) };
    unsafe { vw_close(h) };
    unsafe { vw_gone(slot(h)) };
    assert_eq!(count(CLOSED, 0), 1);
    assert_eq!(
        count(KEYS, 0),
        1,
        "no synthetic up: the module has the press only"
    );
    assert_eq!(
        unsafe { vw_receiver(code) },
        NOBODY,
        "the key is still nobody's, not an orphan of the view"
    );
    assert_eq!(unsafe { vw_walk(slot(h), code, FLAG_UP) }, 1);
    assert_eq!(count(KEYS, 0), 1);
    assert_eq!(unsafe { vw_receiver(code) }, 0);
}

#[test]
fn a_stopped_key_does_not_reach_the_view_that_reuses_the_slot() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    let code = code_of(keys::TRIG5);
    unsafe { vw_walk(slot(h), code, PRESS) };
    unsafe { vw_close(h) };
    unsafe { vw_gone(slot(h)) };
    let g = open(1, 0, 1);
    assert_eq!(slot(g), slot(h), "the slot is reused");
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(slot(g), code, 0x09) }, 1, "repeat");
    assert_eq!(unsafe { vw_walk(slot(g), code, FLAG_UP) }, 1);
    assert_eq!(
        count(KEYS, 1),
        0,
        "the new view heard nothing of the old key"
    );
    assert_eq!(count(KEYS, 0), 1);
    assert_eq!(unsafe { vw_receiver(code) }, 0);
}

#[test]
fn a_press_taken_by_a_closing_view_is_claimed_for_nobody_too() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_close(h) };
    let code = code_of(keys::TRIG1);
    assert_eq!(unsafe { vw_walk(slot(h), code, PRESS) }, 1);
    assert_eq!(unsafe { vw_receiver(code) }, NOBODY);
    unsafe { vw_gone(slot(h)) };
    assert_eq!(
        count(KEYS, 0),
        0,
        "the module never saw the press and gets no up"
    );
}

#[test]
fn a_no_the_module_does_not_use_closes_the_view_once_and_the_firmware_hears_nothing() {
    for with_key in [true, false] {
        let _g = fresh();
        let h = unsafe { vw_open(1, 0, 0, c_int::from(with_key), 1) };
        unsafe { vw_set_key_result(0) };
        unsafe { vw_set_key_down(1) }; // a deferred close would wait for the release
        let code = code_of(keys::NO);
        assert_eq!(unsafe { vw_walk(slot(h), code, PRESS) }, 1, "taken");
        assert_eq!(count(CLOSES, 0), 1, "the close is asked at once");
        assert_eq!(unsafe { vw_defer_pending() }, 0);
        assert_eq!(unsafe { vw_receiver(code) }, NOBODY);
        // held: repeats while the view is closing, then the release
        assert_eq!(unsafe { vw_walk(slot(h), code, 0x09) }, 1, "repeat");
        assert_eq!(unsafe { vw_walk(slot(h), code, 0x09) }, 1, "repeat");
        unsafe { vw_gone(slot(h)) };
        assert_eq!(count(CLOSED, 0), 1, "closed runs once");
        assert_eq!(unsafe { vw_walk(slot(h), code, 0x09) }, 1, "repeat after");
        assert_eq!(unsafe { vw_walk(slot(h), code, FLAG_UP) }, 1, "release");
        assert_eq!(unsafe { vw_receiver(code) }, 0);
        assert_eq!(count(CLOSES, 0), 1, "closed once");
        assert_eq!(
            count(KEYS, 0),
            if with_key { 1 } else { 0 },
            "the module heard the press only, and no synthetic release"
        );
    }
}

#[test]
fn a_no_the_module_uses_is_the_modules_and_does_not_close() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(1) };
    let code = code_of(keys::NO);
    assert_eq!(unsafe { vw_walk(slot(h), code, PRESS) }, 1);
    assert_eq!(unsafe { vw_walk(slot(h), code, FLAG_UP) }, 1);
    assert_eq!(count(CLOSES, 0), 0);
    assert_eq!(count(KEYS, 0), 2, "press and release reached the module");
}

#[test]
fn the_page_that_closed_reopens_one_gets_none_of_the_rest_of_the_no() {
    let _g = fresh();
    unsafe { vw_set_closed_reopens(0, 1) };
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    let code = code_of(keys::NO);
    assert_eq!(unsafe { vw_walk(slot(h), code, PRESS) }, 1);
    unsafe { vw_gone(slot(h)) };
    let b = unsafe { vw_reopened() };
    assert_ne!(b, 0, "closed opened a page");
    unsafe { vw_set_key_result(1) };
    assert_eq!(unsafe { vw_walk(slot(b), code, 0x09) }, 1, "repeat");
    assert_eq!(unsafe { vw_walk(slot(b), code, FLAG_UP) }, 1, "release");
    assert_eq!(count(KEYS, 0), 1, "the new page heard nothing of the key");
    assert_eq!(unsafe { vw_receiver(code) }, 0);
}

#[test]
fn with_two_pages_only_the_top_one_closes_on_an_unused_no() {
    let _g = fresh();
    let below = open(1, 0, 0);
    let top = open(1, 0, 1);
    unsafe { vw_set_key_result(0) };
    // the stock walker offers the top view first and stops at its answer
    assert_eq!(unsafe { vw_walk(slot(top), code_of(keys::NO), PRESS) }, 1);
    assert_eq!(count(CLOSES, 0), 1, "one close, of the top page");
    assert_eq!(count(KEYS, 0), 0, "the page below heard nothing");
    unsafe { vw_gone(slot(top)) };
    assert_eq!((count(CLOSED, 1), count(CLOSED, 0)), (1, 0));
    assert_eq!(unsafe { vw_walk(slot(top), code_of(keys::NO), FLAG_UP) }, 1);
    assert_eq!(unsafe { vw_used() }, 1, "the page below stays");
    let _ = below;
}

#[test]
fn a_page_key_closes_the_view_at_once_and_the_firmware_gets_press_and_release() {
    let _g = fresh();
    unsafe { vw_set_closed_reopens(0, 1) };
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    unsafe { vw_set_key_down(1) }; // a deferred close would wait for the release
    let code = code_of(keys::SRC);
    assert_eq!(unsafe { vw_walk(slot(h), code, PRESS) }, 0, "not claimed");
    assert_eq!(
        count(CLOSES, 0),
        1,
        "the close is asked now, not at the release"
    );
    assert_eq!(unsafe { vw_defer_pending() }, 0);
    assert_eq!(unsafe { vw_receiver(code) }, FIRMWARE);
    // a closing view follows the key default and does not ask for a second close
    assert_eq!(unsafe { vw_walk(slot(h), code_of(keys::FX), PRESS) }, 0);
    assert_eq!(unsafe { vw_walk(slot(h), code_of(keys::FX), FLAG_UP) }, 0);
    assert_eq!(count(CLOSES, 0), 1, "one close only");
    assert_eq!(
        unsafe { vw_walk(slot(h), code, FLAG_UP) },
        0,
        "the release is the firmware's too"
    );
    assert_eq!(unsafe { vw_receiver(code) }, 0);
    assert_eq!(count(CLOSED, 0), 0);
    // the firmware removes the view: `closed` runs once, and the page it opens has the slot
    unsafe { vw_gone(slot(h)) };
    assert_eq!(count(CLOSED, 0), 1);
    let b = unsafe { vw_reopened() };
    assert_ne!(b, 0);
    assert_eq!(
        unsafe { vw_walk(slot(b), NAMED, PRESS) },
        0,
        "the new page takes its own keys"
    );
    assert_eq!(count(CLOSED, 0), 1);
    assert_eq!(unsafe { vw_used() }, 1);
}

#[test]
fn a_closing_view_applies_the_key_default_and_does_not_call_the_module() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    assert_eq!(unsafe { vw_walk(slot(h), code_of(keys::SRC), PRESS) }, 0);
    assert_eq!(
        (count(CLOSES, 0), count(KEYS, 0)),
        (1, 1),
        "the page key closed it"
    );
    // PLAY pressed in the same pass reaches the firmware, not nobody
    let play = code_of(keys::PLAY);
    assert_eq!(unsafe { vw_walk(slot(h), play, PRESS) }, 0, "PLAY passes");
    assert_eq!(
        unsafe { vw_receiver(play) },
        FIRMWARE,
        "and is the firmware's"
    );
    assert_eq!(unsafe { vw_walk(slot(h), play, FLAG_UP) }, 0);
    // a TRIG is still stopped, for nobody
    let trig = code_of(keys::TRIG1);
    assert_eq!(unsafe { vw_walk(slot(h), trig, PRESS) }, 1, "TRIG stops");
    assert_eq!(unsafe { vw_receiver(trig) }, NOBODY);
    assert_eq!(unsafe { vw_walk(slot(h), trig, FLAG_UP) }, 1);
    // NO stops and does not ask again
    assert_eq!(unsafe { vw_walk(slot(h), code_of(keys::NO), PRESS) }, 1);
    // another page key passes and does not ask again
    assert_eq!(unsafe { vw_walk(slot(h), code_of(keys::FLTR), PRESS) }, 0);
    assert_eq!(count(CLOSES, 0), 1, "closed once");
    assert_eq!(
        count(KEYS, 0),
        1,
        "the module was not called for any of them"
    );
}

#[test]
fn a_page_key_with_two_pages_open_closes_both_as_stock_closes_every_stacked_menu() {
    let _g = fresh();
    let below = open(1, 0, 0);
    let top = open(1, 0, 1);
    unsafe { vw_set_key_result(0) };
    let code = code_of(keys::SRC);
    // the stock walker offers the top view first; its close-and-pass leaves the press unclaimed, so the next view is offered it
    assert_eq!(unsafe { vw_walk(slot(top), code, PRESS) }, 0);
    assert_eq!(unsafe { vw_walk(slot(below), code, PRESS) }, 0);
    assert_eq!(count(CLOSES, 0), 2, "both asked, once each");
    assert_eq!(
        unsafe { vw_receiver(code) },
        FIRMWARE,
        "the stock screen gets the press"
    );
}

#[test]
fn func_with_no_closes_the_page_as_no_does() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) };
    unsafe { vw_walk(slot(h), code_of(keys::FUNC), PRESS) }; // FUNC is held
    let no = code_of(keys::NO);
    assert_eq!(unsafe { vw_walk(slot(h), no, PRESS | 2) }, 1, "taken");
    assert_eq!(count(CLOSES, 0), 1, "closed once");
    assert_eq!(unsafe { vw_receiver(no) }, NOBODY, "stopped, as NO");
}

#[test]
fn the_pattern_page_key_reaches_the_firmware_with_press_and_release_and_the_page_stays_open() {
    let _g = fresh();
    let h = open(1, 0, 0);
    unsafe { vw_set_key_result(0) }; // the page does not use PAGE
    let code = code_of(keys::PAGE);
    assert_eq!(
        unsafe { vw_walk(slot(h), code, PRESS) },
        0,
        "the press goes on to the firmware"
    );
    assert_eq!(
        unsafe { vw_receiver(code) },
        FIRMWARE,
        "not claimed: the firmware owns the key"
    );
    assert_eq!(
        unsafe { vw_walk(slot(h), code, FLAG_UP) },
        0,
        "and so does the release"
    );
    assert_eq!(unsafe { vw_receiver(code) }, 0);
    assert_eq!(
        (count(CLOSES, 0), unsafe { vw_used() }),
        (0, 1),
        "the page is not asked to close"
    );
    assert_eq!(count(KEYS, 0), 1, "the page saw the press only");
}

/// Every callback of a view runs as the module that opened it (draw, key, input, closed): the runtime names the owner the running source during the call, and the source that ran before is
/// back after it, for each kind. The owner key 3 is the owner id 2 plus one, so its source is 3; another module's code (source 9) runs when the firmware calls.
#[test]
fn every_callback_of_a_view_runs_as_its_owner_and_the_earlier_source_is_back() {
    const KEY: c_int = 0;
    const INPUT: c_int = 1;
    const DRAW: c_int = 2;
    const CLOSE: c_int = 3;
    let _g = fresh();
    let h = open(3, 0, 0);
    unsafe { rt_set_source(9) };
    unsafe { vw_draw(slot(h)) };
    assert_eq!(unsafe { vw_seen(DRAW, 0) }, 3, "draw");
    assert_eq!(unsafe { rt_source() }, 9);
    unsafe { vw_walk(slot(h), NAMED, 1) };
    assert_eq!(unsafe { vw_seen(KEY, 0) }, 3, "input, of a key");
    assert_eq!(unsafe { rt_source() }, 9);
    unsafe { vw_encoder(slot(h), 0, 1, 0) };
    assert_eq!(unsafe { vw_seen(INPUT, 0) }, 3, "input, of a turn");
    assert_eq!(
        unsafe { vw_input(0, KIND) },
        KIND_ENCODER,
        "the encoder reached input"
    );
    assert_eq!(unsafe { rt_source() }, 9, "after an encoder turn");
    unsafe { vw_close(h) };
    unsafe { vw_gone(slot(h)) };
    assert_eq!(
        unsafe { vw_seen(CLOSE, 0) },
        3,
        "closed, after the view is free"
    );
    assert_eq!(unsafe { rt_source() }, 9);
    unsafe { rt_set_source(0) };
}

/// A view that is closed before it was pushed (opened in a key callback, closed again before the key is released) still tells its module, as that module: `closed` runs as the owner of the new view
/// (owner key 1, source 1) and not as the owner of the key callback that opened it (source 3).
#[test]
fn a_view_closed_before_its_push_runs_closed_as_its_own_owner() {
    const CLOSE: c_int = 3;
    let _g = fresh();
    let h = open(3, 0, 0);
    unsafe { vw_set_key_mode(1) }; // the key callback opens the view of tag 5, owner key 1
    unsafe { vw_walk(slot(h), NAMED, 1) };
    let opened = unsafe { vw_opened() };
    assert_ne!(opened, 0);
    unsafe { rt_set_source(9) };
    unsafe { vw_close(opened) };
    assert_eq!(count(CLOSED, 5), 1);
    assert_eq!(unsafe { vw_seen(CLOSE, 5) }, 1);
    assert_eq!(unsafe { rt_source() }, 9);
    unsafe { rt_set_source(0) };
}

// ---- the module page on top, and the chords of a view ----

const STOCK_VIEW: u32 = 0x9000;
const OWNER: usize = 3;
const NO_LIST: u32 = 0;
const LIST_ONE: u32 = 1;
const LIST_TWO: u32 = 2;
/// `field` of `vw_page`.
const OWNER_OF: c_int = 0;
const ID_OF: c_int = 1;
const COUNT_OF: c_int = 2;
const MODAL_OF: c_int = 3;
const LIST_OF: c_int = 4;

fn on_top(h: usize) {
    unsafe { vw_set_fw_top(fw_view(slot(h))) };
}
fn page() -> Option<()> {
    (unsafe { vw_top_page() } != 0).then_some(())
}

#[test]
fn the_open_page_that_is_on_top_of_the_firmware_stack_is_the_top_page() {
    let _g = fresh();
    let h = unsafe { vw_open_id(OWNER, 0, 0, 7) };
    on_top(h);
    assert!(page().is_some());
    assert_eq!(unsafe { vw_page(OWNER_OF) }, OWNER as u32);
    assert_eq!(unsafe { vw_page(ID_OF) }, dkheader::name_hash("id7"));
    assert_eq!(unsafe { vw_page(COUNT_OF) }, 0, "no chords were given");
    assert_eq!(unsafe { vw_page(MODAL_OF) }, 0);
}

#[test]
fn the_page_that_is_not_the_top_of_the_stack_is_no_top_page() {
    let _g = fresh();
    let below = open(1, 0, 0);
    let above = open(2, 0, 1);
    on_top(above);
    assert!(page().is_some());
    assert_eq!(
        unsafe { vw_page(OWNER_OF) },
        2,
        "the one on top, not the older one"
    );
    unsafe { vw_set_fw_top(STOCK_VIEW) };
    assert!(page().is_none(), "a stock view covers both");
    unsafe { vw_set_fw_top(0) };
    assert!(page().is_none(), "an empty or unreadable stack has no page");
    on_top(below);
    page().unwrap();
    assert_eq!(
        unsafe { vw_page(OWNER_OF) },
        1,
        "the page below is on top once the one above is not"
    );
}

#[test]
fn a_view_of_a_core_module_is_no_top_page_and_no_owner_is_cut_to_fit() {
    let _g = fresh();
    // a core module's owner key is the address of core/ui's token; its low byte alone would be a valid module id
    let core_owner = 0x4012_3403;
    let h = unsafe { vw_open_id(core_owner, 0, 0, 7) };
    on_top(h);
    assert!(page().is_none(), "only a module's page is a top page");
    let module = unsafe { vw_open_id(OWNER, 0, 1, 8) };
    on_top(module);
    page().unwrap();
    assert_eq!(unsafe { vw_page(OWNER_OF) }, OWNER as u32);
}

#[test]
fn an_overlay_or_a_view_with_no_input_is_no_top_page() {
    let _g = fresh();
    let overlay = open(1, OVERLAY, 0);
    on_top(overlay);
    assert!(page().is_none(), "an overlay passes every key on");
    let no_input = unsafe { vw_open(1, 0, 1, 0, 1) };
    on_top(no_input);
    assert!(page().is_none(), "nothing can be called for a key");
}

#[test]
fn a_page_that_is_opening_or_closing_or_gone_is_no_top_page() {
    let _g = fresh();
    let a = open(1, 0, 0);
    unsafe { vw_set_key_mode(1) };
    unsafe { vw_set_key_down(1) };
    unsafe { vw_walk(slot(a), NAMED, PRESS) };
    let opening = unsafe { vw_opened() };
    unsafe { vw_set_fw_top(fw_view(slot(opening))) };
    assert!(
        page().is_none(),
        "the view that waits for its push is not on the stack"
    );
    unsafe { vw_set_key_mode(0) };
    on_top(a);
    assert!(page().is_some());
    unsafe { vw_close(a) };
    assert!(
        page().is_none(),
        "closing: the firmware has not removed it yet"
    );
    unsafe { vw_gone(slot(a)) };
    assert!(page().is_none(), "gone");
}

#[test]
fn the_page_of_an_owner_that_unloaded_is_no_top_page() {
    let _g = fresh();
    let h = open(OWNER, 0, 0);
    on_top(h);
    assert!(page().is_some());
    unsafe { vw_close_owner(OWNER) };
    assert!(
        page().is_none(),
        "its callbacks are dropped and the view closes"
    );
}

#[test]
fn the_chords_a_view_gave_are_kept_and_the_next_list_replaces_them() {
    let _g = fresh();
    let h = open(1, 0, 0);
    on_top(h);
    assert_eq!(unsafe { vw_set_chords(h, 1, 0, 1) }, 0);
    page().unwrap();
    assert_eq!(unsafe { vw_page(LIST_OF) }, LIST_ONE);
    assert_eq!(unsafe { vw_page(COUNT_OF) }, 2);
    assert_eq!(unsafe { vw_page(MODAL_OF) }, 1);
    assert_eq!(unsafe { vw_set_chords(h, 2, 0, 0) }, 0);
    page().unwrap();
    assert_eq!(
        (unsafe { vw_page(LIST_OF) }, unsafe { vw_page(COUNT_OF) }),
        (LIST_TWO, 1)
    );
    assert_eq!(unsafe { vw_page(MODAL_OF) }, 0);
    assert_eq!(
        unsafe { vw_set_chords(h, 0, 0, 0) },
        0,
        "an empty list is a list"
    );
    page().unwrap();
    assert_eq!(
        (unsafe { vw_page(LIST_OF) }, unsafe { vw_page(COUNT_OF) }),
        (NO_LIST, 0)
    );
}

#[test]
fn a_view_that_closed_forgets_its_chords_and_the_next_view_of_its_slot_starts_with_none() {
    let _g = fresh();
    let h = open(1, 0, 0);
    assert_eq!(unsafe { vw_set_chords(h, 1, 0, 1) }, 0);
    unsafe { vw_close(h) };
    unsafe { vw_gone(slot(h)) };
    let again = open(1, 0, 1);
    assert_eq!(slot(again), slot(h), "the same slot");
    on_top(again);
    page().unwrap();
    assert_eq!(
        (unsafe { vw_page(COUNT_OF) }, unsafe { vw_page(MODAL_OF) }),
        (0, 0)
    );
}

#[test]
fn a_wrong_chord_list_is_refused_and_the_view_keeps_the_list_it_had() {
    let _g = fresh();
    let h = open(1, 0, 0);
    on_top(h);
    assert_eq!(unsafe { vw_set_chords(h, 1, 0, 1) }, 0);
    for (which, why) in [
        (3, "no list with a count"),
        (4, "an odd pointer"),
        (5, "too many chords"),
    ] {
        assert_eq!(
            unsafe { vw_set_chords(h, which, 3, 0) },
            dkrt_sdk::E_CONTRACT,
            "{why}"
        );
        page().unwrap();
        assert_eq!(
            (unsafe { vw_page(LIST_OF) }, unsafe { vw_page(MODAL_OF) }),
            (LIST_ONE, 1),
            "{why}"
        );
    }
}

#[test]
fn chords_for_a_handle_that_is_no_open_view_are_refused() {
    let _g = fresh();
    let h = open(1, 0, 0);
    assert_eq!(
        unsafe { vw_set_chords(0, 1, 0, 0) },
        dkrt_sdk::E_NOT_FOUND,
        "no handle"
    );
    unsafe { vw_close(h) };
    unsafe { vw_gone(slot(h)) };
    assert_eq!(
        unsafe { vw_set_chords(h, 1, 0, 0) },
        dkrt_sdk::E_NOT_FOUND,
        "a handle that is closed"
    );
    let reused = open(1, 0, 1);
    assert_eq!(slot(reused), slot(h));
    assert_eq!(
        unsafe { vw_set_chords(h, 1, 0, 0) },
        dkrt_sdk::E_NOT_FOUND,
        "a handle of the slot's earlier view"
    );
    on_top(reused);
    page().unwrap();
    assert_eq!(
        unsafe { vw_page(COUNT_OF) },
        0,
        "the new view was not touched"
    );
}
