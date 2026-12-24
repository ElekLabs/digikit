use super::*;
use crate::firmware::pass_counters::fake::FakePasses;
use crate::firmware::transport::fake::FakeTransport;
use crate::pattern::fields::fake::FakePattern;
use crate::pattern::step_set::StepSet;
use crate::pattern::trig_edit::Op;
use crate::pattern::trigs::fake::FakeTrigs;
use crate::shaping::step_masks::{StepMasks, MASK_BYTES};
use crate::tracks_facet::Dn2Tracks;
use crate::TURN;
use dkrt_abi::profiles::DN2;
use dkrt_sdk::proto::E_STATE;
use dkrt_sdk::{E_BUSY, E_CLAIMED, E_RANGE};
use dkrt_test_support::FakeCore;

type Sequencer = super::Sequencer<FakePasses, Dn2Tracks>;

fn steps(list: &[u32]) -> StepSet {
    list.iter().fold(StepSet::default(), |all, &s| all.with(s))
}

/// The fake pattern's trigs are on track 1 (steps 2 and 4, step 4 muted), every track 16 steps long, and module 1 owns track 1.
fn owned() -> (FakeCore, Sequencer) {
    let core = FakeCore::on_device(DN2.id);
    let mut slot = MaybeUninit::uninit();
    Sequencer::start_in(&core, &mut slot).expect("start");
    // SAFETY: start_in wrote it
    let mut s = unsafe { slot.assume_init() };
    s.shape_claim(&core, 1, 1 << 1).unwrap();
    FakePattern::set(0, 16);
    FakeTrigs::set_state(steps(&[2, 4]), steps(&[4]));
    (core, s)
}

fn edit(set: &[u32], clear: &[u32], mute: &[u32]) -> TrigEdit {
    TrigEdit::new(steps(set), steps(clear), steps(mute)).unwrap()
}

fn run(
    s: &mut Sequencer,
    core: &FakeCore,
    consumer: u8,
    track: u32,
    e: &TrigEdit,
) -> Result<(), Status> {
    s.edit_trigs::<_, FakePattern, FakeTrigs>(core, consumer, track, e)
}

#[test]
fn the_owner_sets_clears_and_mutes_in_one_go() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    run(&mut s, &core, 1, 1, &edit(&[7], &[2], &[9, 4])).unwrap();
    // 9 has no trig and 4 is muted already: only the set and the clear are made, lowest step first
    assert_eq!(FakeTrigs::calls(), [(1, 2, Op::Clear), (1, 7, Op::Set)]);
    assert_eq!(FakeTrigs::state().trigs(), steps(&[4, 7]));
}

#[test]
fn a_mute_keeps_the_trig() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    run(&mut s, &core, 1, 1, &edit(&[], &[], &[2])).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 2, Op::Mute)]);
    assert_eq!(FakeTrigs::state().trigs(), steps(&[2, 4]));
    assert_eq!(FakeTrigs::state().muted(), steps(&[2, 4]));
}

#[test]
fn an_edit_that_changes_nothing_makes_no_call_and_the_same_edit_again_makes_none() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    run(&mut s, &core, 1, 1, &edit(&[2], &[3], &[4, 5])).unwrap();
    assert_eq!(FakeTrigs::calls(), []);
    let e = edit(&[8], &[2], &[]);
    run(&mut s, &core, 1, 1, &e).unwrap();
    let after_once = FakeTrigs::calls().len();
    assert_eq!(after_once, 2);
    run(&mut s, &core, 1, 1, &e).unwrap();
    assert_eq!(FakeTrigs::calls().len(), after_once, "repeated: nothing");
}

#[test]
fn only_the_owner_of_the_track_edits_it() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    let e = edit(&[7], &[], &[]);
    assert_eq!(
        run(&mut s, &core, 2, 1, &e),
        Err(E_CLAIMED),
        "another module"
    );
    assert_eq!(
        run(&mut s, &core, 1, 3, &e),
        Err(E_CLAIMED),
        "a track nobody owns"
    );
    assert_eq!(run(&mut s, &core, 0, 1, &e), Err(E_CLAIMED), "no module");
    assert_eq!(FakeTrigs::calls(), []);
    assert_eq!(FakeTrigs::state().trigs(), steps(&[2, 4]));
}

#[test]
fn a_track_the_device_lacks_is_refused_before_the_owner_is_asked() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    assert_eq!(
        run(&mut s, &core, 1, 16, &edit(&[1], &[], &[])),
        Err(E_RANGE)
    );
    assert_eq!(s.trigs::<FakePattern, FakeTrigs>(16), Err(E_RANGE));
    assert_eq!(FakeTrigs::calls(), []);
}

#[test]
fn a_step_at_or_past_the_length_refuses_the_whole_edit() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    assert_eq!(
        run(&mut s, &core, 1, 1, &edit(&[7, 16], &[2], &[])),
        Err(E_RANGE)
    );
    assert_eq!(
        FakeTrigs::calls(),
        [],
        "the step 7 and the clear were not made either"
    );
    // the step list is the length when the track has one
    FakePattern::set(0, 16);
    FakePattern::set_track(1, 16, 8);
    assert_eq!(
        run(&mut s, &core, 1, 1, &edit(&[8], &[], &[])),
        Err(E_RANGE)
    );
    run(&mut s, &core, 1, 1, &edit(&[7], &[], &[])).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 7, Op::Set)]);
}

#[test]
fn a_length_that_cannot_be_read_refuses_with_nothing_changed() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    FakePattern::clear();
    assert_eq!(run(&mut s, &core, 1, 1, &edit(&[7], &[], &[])), Err(E_BUSY));
    FakePattern::absent();
    assert_eq!(
        run(&mut s, &core, 1, 1, &edit(&[7], &[], &[])),
        Err(dkrt_sdk::E_NOT_FOUND)
    );
    assert_eq!(FakeTrigs::calls(), []);
}

#[test]
fn a_track_object_that_is_not_the_playing_pattern_refuses_with_nothing_changed() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    FakeTrigs::not_writable();
    assert_eq!(
        run(&mut s, &core, 1, 1, &edit(&[7], &[2], &[])),
        Err(E_BUSY)
    );
    assert_eq!(FakeTrigs::calls(), []);
    assert_eq!(FakeTrigs::state().trigs(), steps(&[2, 4]));
}

#[test]
fn an_edit_lands_whole_in_the_pattern_that_played_when_it_began() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    // the user changes the pattern after the first call: the edit goes on in the first one
    FakeTrigs::switch_after(1);
    run(&mut s, &core, 1, 1, &edit(&[7, 8, 9], &[], &[])).unwrap();
    assert_eq!(FakeTrigs::calls().len(), 3);
    assert_eq!(FakeTrigs::table(0).trigs(), steps(&[2, 4, 7, 8, 9]));
    assert_eq!(
        FakeTrigs::table(1).trigs(),
        steps(&[]),
        "the other pattern is untouched"
    );
}

#[test]
fn the_trigs_and_the_writes_are_of_one_pattern_when_a_tick_switches_between_reads() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    // the pattern switches after the first read or resolution: step 2 is a plain trig in pattern 0 and pattern 1 has none. Judged against pattern 1 the mute would be dropped as a no-op
    FakeTrigs::switch_after_reads(1);
    run(&mut s, &core, 1, 1, &edit(&[], &[], &[2])).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 2, Op::Mute)]);
    assert_eq!(FakeTrigs::table(0).muted(), steps(&[2, 4]));
    assert_eq!(FakeTrigs::table(1).trigs(), steps(&[]));
}

#[test]
fn a_step_the_setters_would_skip_is_refused_though_the_wrap_rule_plays_it() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    // mode 0: the setters' length is the pattern's 16, and a step list of 20 makes the pass 20 steps long
    FakePattern::set(0, 16);
    FakePattern::set_track(1, 8, 20);
    assert_eq!(
        run(&mut s, &core, 1, 1, &edit(&[3, 16], &[], &[])),
        Err(E_RANGE)
    );
    assert_eq!(FakeTrigs::calls(), []);
    run(&mut s, &core, 1, 1, &edit(&[15], &[], &[])).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 15, Op::Set)]);
    // another mode: the track's own length word, 8 here, and the list of 20 does not widen it
    FakePattern::set(1, 16);
    FakePattern::set_track(1, 8, 20);
    assert_eq!(
        run(&mut s, &core, 1, 1, &edit(&[8], &[], &[])),
        Err(E_RANGE)
    );
    run(&mut s, &core, 1, 1, &edit(&[7], &[], &[])).unwrap();
}

#[test]
fn a_set_on_a_muted_trig_unmutes_it() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    run(&mut s, &core, 1, 1, &edit(&[4], &[], &[])).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 4, Op::Set)]);
    assert_eq!(FakeTrigs::state().muted(), steps(&[]));
    assert_eq!(FakeTrigs::state().trigs(), steps(&[2, 4]));
    run(&mut s, &core, 1, 1, &edit(&[4], &[], &[])).unwrap();
    assert_eq!(FakeTrigs::calls().len(), 1, "set again: nothing");
}

#[test]
fn any_module_reads_the_trigs_and_the_muted_state() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (_core, s) = owned();
    let t = s.trigs::<FakePattern, FakeTrigs>(1).unwrap();
    assert_eq!((t.trigs(), t.muted()), (steps(&[2, 4]), steps(&[4])));
    FakeTrigs::unreadable();
    assert_eq!(s.trigs::<FakePattern, FakeTrigs>(1), Err(E_BUSY));
}

#[test]
fn the_read_covers_the_steps_of_the_tracks_length_only() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (_core, s) = owned();
    FakeTrigs::set_state(steps(&[2, 15, 16, 100]), steps(&[2, 100]));
    let t = s.trigs::<FakePattern, FakeTrigs>(1).unwrap();
    assert_eq!((t.trigs(), t.muted()), (steps(&[2, 15]), steps(&[2])));
    FakePattern::set(0, 16);
    FakePattern::set_track(1, 16, 8);
    assert_eq!(
        s.trigs::<FakePattern, FakeTrigs>(1).unwrap().trigs(),
        steps(&[2]),
        "a step list is the length"
    );
}

fn mask(steps: &[u32]) -> [u8; MASK_BYTES] {
    let mut m = [0; MASK_BYTES];
    for s in steps {
        m[(*s / 8) as usize] |= 1 << (s % 8);
    }
    m
}

fn freeze(s: &mut Sequencer, core: &FakeCore, consumer: u8, track: u32) -> Result<(), Status> {
    s.freeze_rests::<_, FakePattern, FakeTrigs, FakeTransport>(core, consumer, track)
}

/// Track 1 holds trigs at 2 and 4 (4 muted), so a Freeze has something to mute at 2 and nothing at 4.
#[test]
fn a_freeze_mutes_the_trigs_the_mask_in_force_rests_and_leaves_the_others() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    FakeTransport::set(false);
    FakePasses::set(1, 5);
    // pass 5 is ruled by the mask published for it: it plays step 4 and rests the rest, step 2 included
    StepMasks::publish(&core, 1, 5, mask(&[4]), 0);
    freeze(&mut s, &core, 1, 1).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 2, Op::Mute)]);
    assert_eq!(FakeTrigs::state().muted(), steps(&[2, 4]));
    assert_eq!(FakeTrigs::state().trigs(), steps(&[2, 4]));
    freeze(&mut s, &core, 1, 1).unwrap();
    assert_eq!(FakeTrigs::calls().len(), 1, "a second Freeze makes no call");
}

#[test]
fn a_freeze_of_a_stopped_transport_goes_by_the_first_mask() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    FakeTransport::set(true);
    FakePasses::set(1, 5);
    StepMasks::publish(&core, 1, 0, mask(&[2]), 0);
    StepMasks::publish(&core, 1, 5, mask(&[]), 0);
    freeze(&mut s, &core, 1, 1).unwrap();
    assert_eq!(
        FakeTrigs::calls(),
        [],
        "the first mask plays step 2: nothing to mute"
    );
    StepMasks::publish(&core, 1, 0, mask(&[9]), 0);
    freeze(&mut s, &core, 1, 1).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 2, Op::Mute)]);
    FakeTransport::set(false);
}

#[test]
fn a_freeze_indexes_the_mask_by_the_step_list() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    FakeTransport::set(false);
    FakePasses::set(1, 1);
    // a list of 2: position 0 plays, so steps 2 and 4 play with it
    StepMasks::publish(&core, 1, 1, mask(&[0]), 2);
    freeze(&mut s, &core, 1, 1).unwrap();
    assert_eq!(FakeTrigs::calls(), []);
    // position 1 plays only: steps 2 and 4 rest
    StepMasks::publish(&core, 1, 1, mask(&[1]), 2);
    freeze(&mut s, &core, 1, 1).unwrap();
    assert_eq!(FakeTrigs::calls(), [(1, 2, Op::Mute)]);
}

#[test]
fn a_freeze_is_the_owners_and_needs_a_mask() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (core, mut s) = owned();
    FakeTransport::set(false);
    FakePasses::set(1, 1);
    StepMasks::publish(&core, 1, 1, mask(&[]), 0);
    assert_eq!(
        freeze(&mut s, &core, 2, 1),
        Err(E_CLAIMED),
        "another module"
    );
    assert_eq!(
        freeze(&mut s, &core, 1, 16),
        Err(E_RANGE),
        "a track the device lacks"
    );
    StepMasks::clear(&core, 1);
    assert_eq!(
        freeze(&mut s, &core, 1, 1),
        Err(E_STATE),
        "no mask in force"
    );
    assert_eq!(FakeTrigs::calls(), []);
}
