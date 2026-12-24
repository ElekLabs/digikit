use super::*;
use crate::firmware::pass_counters::fake::FakePasses;
use crate::skipping::silence::{Silence, MASK_BITS};
use crate::TURN;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::{DN2, DT2, ST};
use dkrt_sdk::{E_CLAIMED, E_DECL_FULL, E_REG_DEVICE};
use dkrt_test_support::{FakeCore, ServiceCall};

type Sequencer = super::Sequencer<FakePasses, { DN2.id }>;

/// The voice tracks of the device `id`, from its profile.
fn tracks_of(id: u32) -> u32 {
    DeviceProfile::by_id(id).expect("a profile").tracks
}

fn started(core: &FakeCore) -> Sequencer {
    started_as::<{ DN2.id }>(core)
}

fn started_as<const DEVICE: u32>(core: &FakeCore) -> super::Sequencer<FakePasses, DEVICE> {
    let mut slot = MaybeUninit::uninit();
    super::Sequencer::<FakePasses, DEVICE>::start_in(core, &mut slot).expect("start");
    // SAFETY: start_in wrote it
    unsafe { slot.assume_init() }
}

/// `consumer` opens the service and skips `mask`.
fn skip(s: &mut Sequencer, core: &FakeCore, consumer: u8, mask: u32) -> Result<(), Status> {
    s.open(consumer)?;
    s.skip_tracks(core, consumer, mask)
}

fn silenced(core: &FakeCore) -> std::vec::Vec<u32> {
    (0..MASK_BITS)
        .filter(|&t| !Silence::admits(core, t))
        .collect()
}

#[test]
fn the_claims_of_two_modules_add_up_and_each_replaces_its_own() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    assert_eq!(silenced(&core), []);
    skip(&mut s, &core, 1, 0b0101).unwrap();
    skip(&mut s, &core, 2, 0b0110).unwrap();
    assert_eq!(silenced(&core), [0, 1, 2]);
    skip(&mut s, &core, 1, 0b1000).unwrap();
    assert_eq!(silenced(&core), [1, 2, 3]);
    Provider::<FakeCore>::stop(&mut s, &core);
}

/// A claim names the tracks of the device the owner is for, and no other.
fn refuses_a_bit_at_or_above_the_count<const DEVICE: u32>() {
    let count = tracks_of(DEVICE);
    let core = FakeCore::on_device(DEVICE);
    let mut s = started_as::<DEVICE>(&core);
    s.open(1).unwrap();
    assert_eq!(s.skip_tracks(&core, 1, 1 << count), Err(E_RANGE));
    assert_eq!(silenced(&core), [], "a refused call changes nothing");
    s.skip_tracks(&core, 1, 1 << (count - 1)).unwrap();
    assert_eq!(silenced(&core), [count - 1]);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_bit_at_or_above_the_track_count_is_refused() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    refuses_a_bit_at_or_above_the_count::<{ DT2.id }>();
    refuses_a_bit_at_or_above_the_count::<{ DN2.id }>();
    refuses_a_bit_at_or_above_the_count::<{ ST.id }>();
}

#[test]
fn an_owner_starts_only_on_the_device_it_is_built_for() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    for core in [
        FakeCore::new(),
        FakeCore::on_device(ST.id),
        FakeCore::on_device(99),
    ] {
        let mut slot = MaybeUninit::uninit();
        assert_eq!(
            Sequencer::start_in(&core, &mut slot).err(),
            Some(E_REG_DEVICE)
        );
        assert_eq!(silenced(&core), [], "a refused start publishes nothing");
    }
}

#[test]
fn a_full_table_is_refused() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    for consumer in 1..=crate::skipping::skip_claims::HOLDERS as u8 {
        skip(&mut s, &core, consumer, 1).unwrap();
    }
    assert_eq!(s.open(99), Err(E_DECL_FULL));
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_module_that_goes_gives_its_tracks_back_and_the_others_stay() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    skip(&mut s, &core, 1, 1 << 0).unwrap();
    skip(&mut s, &core, 2, 1 << 5).unwrap();
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    assert_eq!(
        silenced(&core),
        [5],
        "detach lifts only that module's claim"
    );
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn start_and_stop_leave_no_track_silenced() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    skip(&mut s, &core, 1, 1 << 7).unwrap();
    Provider::<FakeCore>::stop(&mut s, &core);
    assert_eq!(silenced(&core), [], "stop clears the mask");
    let mut s = started(&core);
    skip(&mut s, &core, 1, 1 << 7).unwrap();
    let _fresh = started(&core);
    assert_eq!(silenced(&core), [], "a start publishes nothing silenced");
}

/// The step mask of `track` has only the steps of `steps`.
fn mask_of(steps: &[u32]) -> [u8; MASK_BYTES] {
    let mut m = [0; MASK_BYTES];
    for s in steps {
        m[(*s / 8) as usize] |= 1 << (s % 8);
    }
    m
}

fn only_the_owner_publishes_and_the_track_is_the_devices<const DEVICE: u32>() {
    {
        let core = FakeCore::on_device(DEVICE);
        let beyond = tracks_of(DEVICE);
        let mut s = started_as::<DEVICE>(&core);
        core.load_module(1, b"test/first-owner");
        s.shape_claim(&core, 1, 1 << 2).unwrap();
        assert_eq!(
            s.shape_claim(&core, 2, 1 << 2),
            Err(E_CLAIMED),
            "a second module cannot take it"
        );
        let refusals: std::vec::Vec<_> = core
            .calls()
            .into_iter()
            .filter_map(|c| match c {
                ServiceCall::Log { kind, args, .. }
                    if kind == dkrt_sdk::logk::SEQ_CLAIM_REFUSED =>
                {
                    Some(args)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            refusals.len(),
            1,
            "the refusal is logged once, with the track and its owner"
        );
        assert_eq!(refusals[0][..2], [2, 1]);
        assert_eq!(
            refusals[0][2],
            u32::from_be_bytes(*b"test"),
            "and the owner's name"
        );
        assert_eq!(
            s.shape_claim(&core, 2, 1 << beyond),
            Err(E_RANGE),
            "a track the device lacks"
        );
        assert_eq!(s.track_owner(&core, 2), Ok(1));
        assert_eq!(s.track_owner(&core, 3), Ok(0));
        assert_eq!(s.track_owner(&core, beyond), Err(E_RANGE));
        assert_eq!(
            s.shape_mask::<_, crate::pattern::fields::fake::FakePattern>(
                &core,
                2,
                2,
                1,
                mask_of(&[0])
            ),
            Err(E_CLAIMED),
            "not its track"
        );
        assert_eq!(
            s.shape_mask::<_, crate::pattern::fields::fake::FakePattern>(
                &core,
                1,
                3,
                1,
                mask_of(&[0])
            ),
            Err(E_CLAIMED),
            "no one's track"
        );
        assert_eq!(
            s.shape_mask::<_, crate::pattern::fields::fake::FakePattern>(
                &core,
                1,
                beyond,
                1,
                mask_of(&[0])
            ),
            Err(E_RANGE)
        );
        s.shape_mask::<_, crate::pattern::fields::fake::FakePattern>(&core, 1, 2, 1, mask_of(&[0]))
            .unwrap();
        assert!(StepMasks::admits(&core, 2, 0, 1));
        assert!(!StepMasks::admits(&core, 2, 1, 1));
        Provider::<FakeCore>::stop(&mut s, &core);
    }
}

#[test]
fn only_the_owner_of_a_track_publishes_its_mask_and_the_track_is_the_devices() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    only_the_owner_publishes_and_the_track_is_the_devices::<{ DT2.id }>();
    only_the_owner_publishes_and_the_track_is_the_devices::<{ DN2.id }>();
    only_the_owner_publishes_and_the_track_is_the_devices::<{ ST.id }>();
}

#[test]
fn releasing_a_track_or_unloading_the_module_restores_every_step_and_frees_the_track() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    s.shape_claim(&core, 1, 0b11).unwrap();
    s.shape_mask::<_, crate::pattern::fields::fake::FakePattern>(&core, 1, 0, 1, mask_of(&[0]))
        .unwrap();
    s.shape_mask::<_, crate::pattern::fields::fake::FakePattern>(&core, 1, 1, 1, mask_of(&[0]))
        .unwrap();
    assert!(!StepMasks::admits(&core, 0, 5, 1));
    s.shape_release(&core, 2, 0).unwrap();
    assert!(
        !StepMasks::admits(&core, 0, 5, 1),
        "a module cannot release another's track"
    );
    s.shape_release(&core, 1, 0).unwrap();
    assert!(
        StepMasks::admits(&core, 0, 5, 1),
        "released: all steps play"
    );
    assert_eq!(s.track_owner(&core, 0), Ok(0));
    assert!(!StepMasks::admits(&core, 1, 5, 1));
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    assert!(
        StepMasks::admits(&core, 1, 5, 1),
        "unloaded: all steps play"
    );
    assert_eq!(s.track_owner(&core, 1), Ok(0));
    s.shape_claim(&core, 2, 0b11)
        .expect("the tracks are free for the next module");
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn start_and_stop_leave_no_track_owned_or_masked() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    s.shape_claim(&core, 1, 1).unwrap();
    s.shape_mask::<_, crate::pattern::fields::fake::FakePattern>(&core, 1, 0, 1, mask_of(&[0]))
        .unwrap();
    Provider::<FakeCore>::stop(&mut s, &core);
    assert!(StepMasks::admits(&core, 0, 5, 1));
    let s = started(&core);
    assert_eq!(s.track_owner(&core, 0), Ok(0));
}

#[test]
fn the_pass_callbacks_run_before_the_owner_is_entered() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    core.load_module(1, b"test/mantra");
    unsafe extern "C" fn nothing(_: *mut u8, _: u32) {}
    // SAFETY: a test function of the loaded module
    let call = unsafe { ModuleCallback::of(&core, 1, nothing, core::ptr::null_mut()) }.unwrap();
    s.on_pass(&core, 1, call).unwrap();
    s.shape_claim(&core, 1, 1).unwrap();
    <Sequencer as Ticker<FakeCore>>::pre_tick(&core, tick_phase::LATE);
    assert!(
        core.calls
            .borrow()
            .iter()
            .all(|c| !matches!(c, dkrt_test_support::ServiceCall::CallModule { .. })),
        "only the early phase polls"
    );
    <Sequencer as Ticker<FakeCore>>::pre_tick(&core, tick_phase::EARLY);
    assert!(core.calls.borrow().iter().any(|c| matches!(
        c,
        dkrt_test_support::ServiceCall::CallModule { owner: 1, .. }
    )));
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn track_length_refuses_a_track_the_device_lacks_and_reads_the_firmware_for_the_rest() {
    use crate::pattern::fields::fake::FakePattern;
    use dkrt_sdk::E_RANGE;
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(ST.id);
    let s = started_as::<{ ST.id }>(&core);
    FakePattern::set(0, 24);
    assert_eq!(s.track_length::<FakePattern>(0), Ok(24));
    assert_eq!(s.track_length::<FakePattern>(ST.tracks), Err(E_RANGE));
    FakePattern::clear();
    assert_eq!(s.track_length::<FakePattern>(0), Err(dkrt_sdk::E_BUSY));
    FakePattern::absent();
    assert_eq!(s.track_length::<FakePattern>(0), Err(dkrt_sdk::E_NOT_FOUND));
}

/// The count of the step list is read when the mask is published and decides how the mask is indexed.
#[test]
fn a_published_mask_takes_the_step_list_count_of_its_track_at_that_moment() {
    use crate::pattern::fields::fake::FakePattern;
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let mut s = started(&core);
    s.shape_claim(&core, 1, 0b111).unwrap();
    let publish = |s: &mut Sequencer, track, pass| {
        s.shape_mask::<_, FakePattern>(&core, 1, track, pass, mask_of(&[8]))
            .unwrap()
    };
    FakePattern::set(1, 64);
    FakePattern::set_track(0, 64, 32);
    FakePattern::set_track(1, 64, 0);
    publish(&mut s, 0, 1);
    publish(&mut s, 1, 1);
    assert!(StepMasks::admits(&core, 0, 40, 1), "list of 32: position 8");
    assert!(!StepMasks::admits(&core, 0, 41, 1));
    assert!(!StepMasks::admits(&core, 1, 40, 1), "no list: by the step");
    // the list is cleared: the mask in force keeps its count, the next one has none
    FakePattern::set_track(0, 64, 0);
    assert!(StepMasks::admits(&core, 0, 40, 1));
    publish(&mut s, 0, 2);
    assert!(!StepMasks::admits(&core, 0, 40, 2));
    // the list changes to 16
    FakePattern::set_track(0, 64, 16);
    publish(&mut s, 0, 3);
    assert!(StepMasks::admits(&core, 0, 40, 3), "40 % 16 is 8");
    assert!(!StepMasks::admits(&core, 0, 48, 3), "48 % 16 is 0");
    // no live pattern, then a port without the fields: the mask is indexed by the step, as before
    FakePattern::clear();
    publish(&mut s, 0, 4);
    assert!(!StepMasks::admits(&core, 0, 40, 4));
    FakePattern::absent();
    publish(&mut s, 0, 5);
    assert!(StepMasks::admits(&core, 0, 8, 5));
    assert!(!StepMasks::admits(&core, 0, 40, 5));
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn the_page_is_the_firmware_one_value_and_no_project_is_busy() {
    use crate::firmware::view_page::fake::FakeViewPage;
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DN2.id);
    let s = started(&core);
    FakeViewPage::set(2);
    assert_eq!(s.page::<FakeViewPage>(), Ok(2));
    FakeViewPage::clear();
    assert_eq!(s.page::<FakeViewPage>(), Err(dkrt_sdk::E_BUSY));
    FakeViewPage::absent(true);
    assert_eq!(s.page::<FakeViewPage>(), Err(dkrt_sdk::E_NOT_FOUND));
    FakeViewPage::absent(false);
}

#[test]
fn position_refuses_a_track_the_device_lacks_and_answers_the_step_the_track_plays() {
    use crate::firmware::current_steps::fake::FakeSteps;
    use crate::firmware::transport::fake::FakeTransport;
    use crate::pattern::fields::fake::FakePattern;
    use dkrt_sdk::E_RANGE;
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(ST.id);
    let s = started_as::<{ ST.id }>(&core);
    FakeTransport::set(false);
    FakePattern::set(0, 16);
    FakeSteps::set(2, 7);
    assert_eq!(
        s.position::<FakePattern, FakeSteps, FakeTransport>(2),
        Ok(7)
    );
    assert_eq!(
        s.position::<FakePattern, FakeSteps, FakeTransport>(ST.tracks),
        Err(E_RANGE)
    );
    FakeTransport::set(true);
    assert_eq!(
        s.position::<FakePattern, FakeSteps, FakeTransport>(2),
        Err(dkrt_sdk::proto::E_STATE)
    );
}
