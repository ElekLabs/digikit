use super::*;
use crate::firmware::pass_counters::fake::FakePasses;
use crate::firmware::transport::fake::FakeTransport;
use crate::leds::trig_look::{Dn2TrigLook, Dt2TrigLook, StTrigLook};
use crate::pattern::fields::fake::FakeTrigs;
use crate::TURN;
use dkrt_test_support::FakeCore;

const PASS: u32 = 5;

/// A mask that plays steps 0 and 8 and rests the others, in force for `PASS` of track 1.
fn rest_all_but_two(core: &FakeCore) {
    let mut mask = [0u8; 16];
    mask[0] = 1;
    mask[1] = 1;
    StepMasks::clear_all(core);
    StepMasks::publish(core, 1, PASS, mask, 0);
    FakePasses::set(1, PASS);
    FakeTransport::set(false);
}

fn recolour<L: TrigLook>(core: &FakeCore, write: LedWrite) -> Option<u32> {
    TrigLed::recolour::<FakeCore, FakePasses, FakeTransport, FakeTrigs, L>(core, &write)
}

/// The decision table of finding 205 section 1, for one device: what a write of the step loop becomes when the step is rested (a track with a mask that rests it) and when it is not.
fn table<L: TrigLook>() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    rest_all_but_two(&core);
    let (plain, rested) = (L::plain(), L::rested());
    assert_ne!(plain, rested, "the look differs from the playing trig");
    let rested_step = 5;
    let playing_step = 8;
    // a plain trig, in the layer of the trig keys
    assert_eq!(
        recolour::<L>(&core, LedWrite::of(1, rested_step, 2, plain)),
        Some(rested)
    );
    assert_eq!(
        recolour::<L>(&core, LedWrite::of(1, playing_step, 2, plain)),
        None,
        "a trig that plays keeps its value"
    );
    // every other write of the loop stays: the layers and values of finding 205 that are not a plain trig
    for (layer, value) in [
        (1, plain),
        (4, plain),
        (0, plain),
        (2, 0x41),
        (2, 0x21),
        (2, 0x85),
        (2, 0x1a),
        (2, 0),
        (2, 0x17),
    ] {
        if (layer, value) == (2, plain) {
            continue;
        }
        assert_eq!(
            recolour::<L>(&core, LedWrite::of(1, rested_step, layer, value)),
            None,
            "layer {layer} value {value:#x} is not a plain trig"
        );
    }
    // another track: nobody shapes it
    assert_eq!(
        recolour::<L>(&core, LedWrite::of(2, rested_step, 2, plain)),
        None
    );
    // a track the table does not cover (the FX track of a device, a stray index)
    assert_eq!(
        recolour::<L>(&core, LedWrite::of(40, rested_step, 2, plain)),
        None
    );
    StepMasks::clear_all(&core);
}

#[test]
fn the_decision_table_on_every_device() {
    table::<Dt2TrigLook>();
    table::<Dn2TrigLook>();
    table::<StTrigLook>();
}

#[test]
fn a_track_with_no_mask_keeps_every_trig() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    StepMasks::clear_all(&core);
    FakePasses::set(1, PASS);
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 5, 2, Dt2TrigLook::plain())),
        None
    );
}

#[test]
fn the_pass_is_the_tracks_counter_now() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    rest_all_but_two(&core);
    // the mask of PASS waits; the counter has not reached it: the stock trigs show
    FakePasses::set(1, PASS - 1);
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 5, 2, 0x11)),
        None,
        "before its pass nothing rests"
    );
    FakePasses::set(1, PASS);
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 5, 2, 0x11)),
        Some(0x1a)
    );
    StepMasks::clear_all(&core);
}

#[test]
fn the_look_of_each_device_is_its_own_single_value() {
    assert_eq!((Dt2TrigLook::plain(), Dt2TrigLook::rested()), (0x11, 0x1a));
    assert_eq!((Dn2TrigLook::plain(), Dn2TrigLook::rested()), (0x11, 0x1a));
    assert_eq!((StTrigLook::plain(), StTrigLook::rested()), (3, 4));
}

#[test]
fn a_stopped_transport_shows_the_first_mask_and_a_paused_one_the_pass_paused() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    rest_all_but_two(&core);
    let write = LedWrite::of(1, 5, 2, 0x11);
    // paused or playing: the counter's pass rules; the first mask, if any, is for the next start
    let mut first = [0u8; 16];
    first[0] = 0x20; // plays step 5 only
    StepMasks::publish(&core, 1, 0, first, 0);
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, write),
        Some(0x1a),
        "playing or paused: pass 5"
    );
    FakeTransport::set(true);
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, write),
        None,
        "stopped: the first mask plays step 5"
    );
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 8, 2, 0x11)),
        Some(0x1a),
        "stopped: the first mask rests step 8, which the last pass played"
    );
    // a track with no first mask: the next start plays as programmed, so a stopped transport rests nothing, though the pass last played rests every step
    StepMasks::clear(&core, 1);
    StepMasks::publish(&core, 1, PASS, [0u8; 16], 0);
    assert_eq!(recolour::<Dt2TrigLook>(&core, write), None);
    FakeTransport::set(false);
    StepMasks::clear_all(&core);
}

/// The layer of a step with a lock (finding 205 section 5b): the same value for a trig with a lock and for a lock alone, so the trig bit tells them apart.
const LAYER_LOCK: u32 = 3;

#[test]
fn a_rested_trig_with_a_lock_is_recoloured_in_layer_3_and_a_lone_lock_is_not() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    rest_all_but_two(&core);
    let plain = Dt2TrigLook::plain();
    FakeTrigs::set(1 << 5);
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 5, LAYER_LOCK, plain)),
        Some(0x1a),
        "a trig with a lock rests like any trig"
    );
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 6, LAYER_LOCK, plain)),
        None,
        "a lock without a trig is left alone"
    );
    // not rested: the playing trig with a lock stays
    FakeTrigs::set(1 << 8);
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 8, LAYER_LOCK, plain)),
        None
    );
    // muted and edited steps in layer 3 stay, with or without the bit
    FakeTrigs::set(1 << 5);
    for value in [0x41, 0x21] {
        assert_eq!(
            recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 5, LAYER_LOCK, value)),
            None
        );
    }
    // a trig that cannot be read is not claimed
    FakeTrigs::set_unreadable();
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 5, LAYER_LOCK, plain)),
        None
    );
    StepMasks::clear_all(&core);
}

#[test]
fn layer_3_asks_the_trig_only_after_the_mask_rests_the_step() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    rest_all_but_two(&core);
    // an unreadable pattern would hide a trig; a playing step must not even look
    FakeTrigs::set_unreadable();
    assert_eq!(
        recolour::<Dt2TrigLook>(&core, LedWrite::of(1, 8, LAYER_LOCK, 0x11)),
        None
    );
    StepMasks::clear_all(&core);
}
