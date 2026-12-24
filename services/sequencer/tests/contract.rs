//! The host contract of the sequencer service, the one the other services have: `provider_contract` over the fake platform on every profile, and the trig path through the service file.
//!
//! The call lists below stand for the fixture `tests/fixtures/modules/sequencer-skip`: its `init` opens the service and claims tracks. The service owns no record kind and no part, so
//! the contract drives the owner's verbs (what the file's exports call) and shows the claims through the silence mask the trig builder hook reads.
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::{DN2, DT2, ST};
use dkrt_abi::site_frame::{CONSUMED, CONTINUE, FRAME_BYTES};
use dkrt_sdk::{E_BUSY, E_CLAIMED, E_NOT_FOUND, E_RANGE};
use dkrt_svc_sequencer::MASK_BITS;
use dkrt_svc_sequencer::MASK_BYTES;
use dkrt_svc_sequencer::{PatternFields, TrackFields, TrigBuild, TrigState, TrigStateHome};
use dkrt_test_support::contract::{locked, Dsp, Fixture, Init, Lifecycle, Module, Rows};
use dkrt_test_support::{provider_contract, subject, FakeCore, Provided, Recipe, RowBuilder};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

#[cfg(not(feature = "as-service-file"))]
compile_error!("the service file is compiled into this test with the `as-service-file` feature on: without it the file's own unit tests join this binary and share its statics (they run once, in the file's own workspace)");

// the service file's source: its `service!` call is the one place that lists the parts
// (the file is compiled as its own workspace, where its export docs are not linted for `# Safety`)
#[allow(clippy::missing_safety_doc)]
#[path = "../dks/src/lib.rs"]
pub mod file;
// the file's own paths (`crate::Owner`, `crate::passes`) name the root of this test
pub use file::{device_profile, exports, firmware, Owner, DK_SVC_OWNER};

/// The owner as the service file builds it.
type Sequencer = Owner;
/// The owner for the device `T`.
type Owned<const DEVICE: u32> =
    dkrt_svc_sequencer::Sequencer<firmware::passes::FirmwarePasses, DEVICE>;
/// The device this file is built for.
use device_profile::PROFILE;

/// The parts the file adopts: none. `DEVICE` is the device id: the file builds for one, the contract runs the owner over each.
struct SequencerRecipe<const DEVICE: u32>;

impl<const DEVICE: u32> Recipe for SequencerRecipe<DEVICE> {
    type P = Owned<DEVICE>;
    const NAME: &'static str = "sequencer";
    fn parts(b: RowBuilder<Self::P>) -> RowBuilder<Self::P> {
        b
    }
}

/// The module whose `init` runs claims `mask` for its own record (the handle is record + 1).
fn claim<const DEVICE: u32>(init: &mut Init, mask: u32) {
    let consumer = init.rec as u8 + 1;
    let core = init.core;
    subject::<Owned<DEVICE>, _>(|s| {
        s.open(consumer).expect("open");
        s.skip_tracks(core, consumer, mask).expect("skip");
    });
}
fn a<const DEVICE: u32>(init: &mut Init) {
    claim::<DEVICE>(init, 0b0101);
}
fn b<const DEVICE: u32>(init: &mut Init) {
    claim::<DEVICE>(init, 0b0010);
}
/// The keys of `a` with another claim.
fn a2<const DEVICE: u32>(init: &mut Init) {
    claim::<DEVICE>(init, 0b1000);
}
/// A record of a kind no service owns: the commit refuses it, and the claim of the module (none made) stays out.
fn stray_record(init: &mut Init) {
    init.record(0x7fff, &[0; 8]);
}

/// The file's state.
fn trig_state() -> &'static TrigState {
    firmware::passes::FirmwarePasses::trig_state()
}

/// The service's own view: the tracks the interrupt skips.
fn state(core: &FakeCore) -> Vec<u32> {
    (0..MASK_BITS)
        .filter(|&t| !trig_state().silence().admits(core, t))
        .collect()
}

fn module(sel: u32, init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups: &[],
        init,
        dsp: Dsp::default(),
    }
}

fn fixture<const DEVICE: u32>() -> Fixture {
    Fixture {
        name: "sequencer-skip",
        device: DEVICE,
        service: 0,
        kinds: &[],
        image: |_| {},
        state,
        a: module(0, a::<DEVICE>),
        b: module(1, b::<DEVICE>),
        a2: module(0, a2::<DEVICE>),
        enable: &[],
        parks_rows: false,
        kept: |_, _, _| false,
        kept_dsp: |_, _, _| false,
        rows: Rows::NONE,
        absent_rows: None,
        live: None,
        stateless: false,
        salt_same: &[
            (
                "memory",
                "the claims are the service's own state, shown by the state view; no firmware word",
            ),
            ("dsp", "a skip claim has no DSP section"),
            ("settings", "a load writes no setting"),
        ],
        bad: module(2, stray_record),
        // none: the service has no `apply`, so no refusal comes after a write
        bad_late: None,
        rules: false,
        parked_knobs: None,
        survives: None,
    }
}

/// Load, unload and reload leave no claim behind, and a claim never survives its module.
#[test]
fn the_sequencer_service_passes_the_contract_on_every_profile() {
    // the owner is built for one device: each impl runs on its own profile (and the file's own is one of them)
    provider_contract::<SequencerRecipe<{ DT2.id }>>(&fixture::<{ DT2.id }>());
    provider_contract::<SequencerRecipe<{ DN2.id }>>(&fixture::<{ DN2.id }>());
    provider_contract::<SequencerRecipe<{ ST.id }>>(&fixture::<{ ST.id }>());
}

/// The id of the device the file is built for: its profile has the voice tracks the claims name (tracks 0 to 3).
fn with_tracks() -> u32 {
    const { assert!(PROFILE.tracks > 3) };
    PROFILE.id
}

/// A builder frame for `track`, as the relay stub hands it to the hook.
fn frame_for(track: u32) -> Vec<u32> {
    let mut f = vec![0u32; FRAME_BYTES / 4];
    f.extend([0, track, 0, 0, 0, 0, 0, 0]);
    f
}

/// What the relay is told for a builder call on `track`: the trig plays (`CONTINUE`) or the call is consumed with no event (`CONSUMED`, d0 = `NO_EVENT`).
fn relay(track: u32) -> (u32, u32) {
    let mut f = frame_for(track);
    // SAFETY: the buffer is a builder frame
    let word = unsafe { file::hooks::isr_build_trig_call(f.as_mut_ptr(), 0) };
    (word, f[0])
}

/// The step-to-trig path of the file: the claims of the modules that run decide each builder call, through the exports a module's `init` links.
#[test]
fn a_claimed_track_is_consumed_at_the_builder_call_and_the_others_continue() {
    let _t = locked();
    stubs::DEVICE.store(with_tracks(), std::sync::atomic::Ordering::SeqCst);
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    file::dk_svc_start().expect("start");
    let open = |module: u32| {
        stubs::RUNNING.store(module, std::sync::atomic::Ordering::SeqCst);
        let mut h: *mut u8 = std::ptr::null_mut();
        // SAFETY: the context is only compared; `h` is writable
        assert_eq!(
            unsafe { exports::dk_sequencer_open(std::ptr::null_mut(), &mut h) },
            0
        );
        h
    };
    let (h1, h2) = (open(1), open(2));
    // SAFETY: handles from `open`
    unsafe {
        assert_eq!(relay(2), (CONTINUE, 0), "no claim: every track plays");
        stubs::RUNNING.store(1, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(exports::dk_sequencer_skip_tracks(h1, 1 << 2), 0);
        assert_eq!(
            relay(2),
            (CONSUMED, TrigBuild::NO_EVENT),
            "the claimed track gets no event"
        );
        assert_eq!(relay(3), (CONTINUE, 0));
        stubs::RUNNING.store(2, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(exports::dk_sequencer_skip_tracks(h2, 1 << 3), 0);
        assert_eq!(relay(2).0, CONSUMED, "the claims add up");
        assert_eq!(relay(3).0, CONSUMED);
    }
    // the service stops: no track stays silent
    file::dk_svc_stop();
    assert_eq!(relay(2), (CONTINUE, 0));
    assert_eq!(relay(3), (CONTINUE, 0));
    stubs::RUNNING.store(0, std::sync::atomic::Ordering::SeqCst);
    stubs::DEVICE.store(0, std::sync::atomic::Ordering::SeqCst);
}

/// What the last `shape_*` call of a module's `init` answered (`i32::MIN` before any call).
static ANSWER: AtomicI32 = AtomicI32::new(i32::MIN);

fn answered(
    init: &mut Init,
    call: impl FnOnce(&mut Sequencer, &FakeCore, u8) -> Result<(), dkrt_abi::provider::Status>,
) {
    let consumer = init.rec as u8 + 1;
    let core = init.core;
    let r = subject::<Sequencer, _>(|s| {
        let _ = s.open(consumer);
        call(s, core, consumer)
    });
    ANSWER.store(r.err().unwrap_or(0), Ordering::SeqCst);
}
/// The module that owns track 1 for trig shaping.
fn owns_track_1(init: &mut Init) {
    answered(init, |s, c, me| s.shape_claim(c, me, 0b10));
}
/// The module that publishes the step mask of track 1 for pass 5 (steps 0 plays, 1 rests).
fn rests_step_1(init: &mut Init) {
    answered(init, |s, c, me| {
        let mut mask = [0u8; MASK_BYTES];
        mask[0] = 1;
        s.shape_mask::<_, SetPattern>(c, me, 1, 5, mask)
    });
}
/// The module that publishes a step mask for a track it does not own.
fn masks_a_track_it_lacks(init: &mut Init) {
    answered(init, |s, c, me| {
        s.shape_mask::<_, SetPattern>(c, me, 1, 5, [0; MASK_BYTES])
    });
}

/// The ownership cases run on the first profile that has track 1.
fn ownership<R>(
    case: impl FnOnce(&Fixture, &Lifecycle<'_, Provided<SequencerRecipe<{ PROFILE.id }>>>) -> R,
) -> R {
    let _g = locked();
    let mut f = fixture::<{ PROFILE.id }>();
    f.a = module(0, owns_track_1);
    f.b = module(1, masks_a_track_it_lacks);
    let lc = Lifecycle::<Provided<SequencerRecipe<{ PROFILE.id }>>>::new(&f);
    ANSWER.store(i32::MIN, Ordering::SeqCst);
    case(&f, &lc)
}

fn owner_of(lc: &Lifecycle<'_, Provided<SequencerRecipe<{ PROFILE.id }>>>, track: u32) -> u8 {
    let core = &lc.core;
    subject::<Sequencer, _>(|s| s.track_owner(core, track)).expect("track in range")
}

/// A second module's claim of an owned track is refused with `E_CLAIMED`, and the first owner keeps the track.
#[test]
fn a_second_claim_of_an_owned_track_is_refused_and_the_first_owner_keeps_it() {
    ownership(|f, lc| {
        assert_eq!(lc.load(0, &f.a), 0);
        assert_eq!(ANSWER.load(Ordering::SeqCst), 0, "the first claim succeeds");
        let rival = module(1, |init| {
            answered(init, |s, c, me| s.shape_claim(c, me, 0b10))
        });
        assert_eq!(
            lc.load(1, &rival),
            0,
            "a refused claim does not fail the load"
        );
        assert_eq!(ANSWER.load(Ordering::SeqCst), E_CLAIMED);
        assert_eq!(owner_of(lc, 1), 1, "the first module still owns it");
    });
}

/// The track-owner query names the module (record + 1) that owns a track, 0 for a track nobody owns, and `E_RANGE` for a track the device lacks.
#[test]
fn the_track_owner_query_names_the_owner() {
    ownership(|f, lc| {
        assert_eq!(owner_of(lc, 1), 0, "before any claim");
        assert_eq!(lc.load(0, &f.a), 0);
        assert_eq!(owner_of(lc, 1), 1);
        assert_eq!(owner_of(lc, 0), 0, "an unclaimed track has no owner");
        let core = &lc.core;
        assert!(subject::<Sequencer, _>(|s| s.track_owner(core, 99)).is_err());
    });
}

/// A pattern reader the test sets: the owner's track-length query over a seam, as the service file's firmware reader is.
struct SetPattern;

static SET_PATTERN: Mutex<Result<TrackFields, i32>> = Mutex::new(Err(E_NOT_FOUND));

impl PatternFields for SetPattern {
    fn read(_track: u32) -> Result<TrackFields, i32> {
        *SET_PATTERN.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn pattern_is(read: Result<TrackFields, i32>) {
    *SET_PATTERN.lock().unwrap_or_else(|e| e.into_inner()) = read;
}

/// The track-length query reaches a value through the pattern reader, refuses a track the device lacks, and passes the reader's "ask again" (`E_BUSY`) and "no such field" (`E_NOT_FOUND`) on as they are.
#[test]
fn the_track_length_query_gives_the_pattern_length_and_keeps_busy_apart_from_not_found() {
    ownership(|_, _| {
        subject::<Sequencer, _>(|s| {
            pattern_is(Ok(TrackFields {
                mode: 1,
                pattern_length: 16,
                track_length: 12,
                step_list: 0,
            }));
            assert_eq!(s.track_length::<SetPattern>(1), Ok(12));
            assert_eq!(s.track_length::<SetPattern>(99), Err(E_RANGE));
            pattern_is(Err(E_BUSY));
            assert_eq!(s.track_length::<SetPattern>(1), Err(E_BUSY));
            pattern_is(Err(E_NOT_FOUND));
            assert_eq!(s.track_length::<SetPattern>(1), Err(E_NOT_FOUND));
        });
    });
}

/// Unloading the owner releases its tracks: the track has no owner, a later claim by another module succeeds, and the step masks and the trig hook admit the track again.
#[test]
fn unloading_the_owner_releases_its_tracks_so_a_later_claim_succeeds() {
    ownership(|_, lc| {
        // the owner claims the track and publishes its mask in one load
        let both = module(0, |init| {
            owns_track_1(init);
            rests_step_1(init);
        });
        assert_eq!(lc.load(0, &both), 0);
        assert_eq!(ANSWER.load(Ordering::SeqCst), 0);
        assert!(
            !trig_state().masks().admits(&lc.core, 1, 1, 5),
            "the mask rests step 1"
        );
        lc.unload(0);
        assert_eq!(owner_of(lc, 1), 0, "the track has no owner");
        assert!(
            trig_state().masks().admits(&lc.core, 1, 1, 5),
            "every step plays again"
        );
        assert!(
            trig_state().silence().admits(&lc.core, 1),
            "the trig hook admits the track"
        );
        assert_eq!(lc.load(1, &module(1, owns_track_1)), 0);
        assert_eq!(ANSWER.load(Ordering::SeqCst), 0, "a later claim succeeds");
        assert_eq!(owner_of(lc, 1), 2);
    });
}

/// A published step mask rests a step on its pass and only on that pass.
#[test]
fn a_published_step_mask_rests_its_step_on_its_pass() {
    ownership(|_, lc| {
        let both = module(0, |init| {
            owns_track_1(init);
            rests_step_1(init);
        });
        assert_eq!(lc.load(0, &both), 0);
        assert!(
            trig_state().masks().admits(&lc.core, 1, 0, 5),
            "step 0 plays"
        );
        assert!(
            !trig_state().masks().admits(&lc.core, 1, 1, 5),
            "step 1 rests on pass 5"
        );
        assert!(
            trig_state().masks().admits(&lc.core, 2, 1, 5),
            "another track is untouched"
        );
    });
}

/// A module that does not own a track cannot publish its step mask: `E_CLAIMED`, and the steps keep playing.
#[test]
fn a_mask_for_a_track_the_module_does_not_own_is_refused() {
    ownership(|f, lc| {
        assert_eq!(lc.load(1, &f.b), 0);
        assert_eq!(ANSWER.load(Ordering::SeqCst), E_CLAIMED);
        assert!(trig_state().masks().admits(&lc.core, 1, 1, 5));
    });
}

/// The grid's LED write as the relay hands it to the hook: D3 the track, D5 the step, the layer and the value on the site's stack. Returns the relay word and the value word afterwards.
fn led_write(track: u32, step: u32, layer: u32, value: u32) -> (u32, u32) {
    let mut f = vec![0u32; FRAME_BYTES / 4];
    f[3] = track;
    f[5] = step;
    f.extend([0, layer, value]);
    // SAFETY: the buffer is the frame of an LED write, with the loop's two stack words
    let word = unsafe { file::hooks::grid_trig_led(f.as_mut_ptr(), 0) };
    (word, *f.last().unwrap())
}

/// The hook answers `CONTINUE` always: the tail makes the setter call. It writes the device's rested value into the value word for a plain trig of a rested step and for nothing else, and a track with no mask keeps the stock values (the service's stop clears every mask).
#[test]
fn the_grid_hook_recolours_only_a_plain_trig_on_a_rested_step() {
    let _t = locked();
    let (plain, rested) = (
        device_profile::TRIG_LOOK.plain(),
        device_profile::TRIG_LOOK.rested(),
    );
    // host build: the pass counter reads 0, so the mask for pass 0 is the one that rules
    let mut mask = [0u8; MASK_BYTES];
    mask[0] = 1;
    stubs::DEVICE.store(with_tracks(), Ordering::SeqCst);
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    file::dk_svc_start().expect("start");
    stubs::RUNNING.store(1, Ordering::SeqCst);
    let mut h: *mut u8 = std::ptr::null_mut();
    // SAFETY: the context is only compared; `h` is writable and `mask` is 16 bytes
    unsafe {
        assert_eq!(exports::dk_sequencer_open(std::ptr::null_mut(), &mut h), 0);
        assert_eq!(exports::dk_sequencer_shape_claim(h, 1 << 1), 0);
        assert_eq!(exports::dk_sequencer_shape_mask(h, 1, 0, mask.as_ptr()), 0);
    }
    assert_eq!(
        led_write(1, 5, 2, plain),
        (CONTINUE, rested),
        "a rested plain trig"
    );
    assert_eq!(
        led_write(1, 0, 2, plain),
        (CONTINUE, plain),
        "a step the mask plays"
    );
    assert_eq!(
        led_write(1, 5, 3, plain),
        (CONTINUE, plain),
        "another layer"
    );
    assert_eq!(led_write(1, 5, 2, 0x41), (CONTINUE, 0x41), "a muted trig");
    assert_eq!(
        led_write(2, 5, 2, plain),
        (CONTINUE, plain),
        "a track nobody shapes"
    );
    file::dk_svc_stop();
    assert_eq!(
        led_write(1, 5, 2, plain),
        (CONTINUE, plain),
        "no mask: stock"
    );
    stubs::RUNNING.store(0, Ordering::SeqCst);
    stubs::DEVICE.store(0, Ordering::SeqCst);
}
