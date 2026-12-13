//! The host contract of the sequencer service, the one the other services have: `provider_contract` over the fake platform on every profile, and the trig path through the service file.
//!
//! The call lists below stand for the fixture `tests/fixtures/modules/sequencer-skip`: its `init` opens the service and claims tracks. The service owns no record kind and no part, so
//! the contract drives the owner's verbs (what the file's exports call) and shows the claims through the silence mask the trig builder hook reads.
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::ALL;
use dkrt_abi::site_frame::{CONSUMED, CONTINUE, FRAME_BYTES};
use dkrt_svc_sequencer::silence::MASK_BITS;
use dkrt_svc_sequencer::{Sequencer, Silence, TrigBuild};
use dkrt_test_support::contract::{Dsp, Fixture, Init, Module, Rows};
use dkrt_test_support::{provider_contract, subject, FakeCore, Recipe, RowBuilder};
use std::sync::Mutex;

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

// the service file's source: its `service!` call is the one place that lists the parts
#[path = "../dks/src/lib.rs"]
pub mod file;
pub use file::{builder, DK_SVC_OWNER};

/// The silence mask is one static per process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// The parts the file adopts: none.
struct SequencerRecipe;

impl Recipe for SequencerRecipe {
    type P = Sequencer;
    const NAME: &'static str = "sequencer";
    fn parts(b: RowBuilder<Sequencer>) -> RowBuilder<Sequencer> {
        b
    }
}

/// The module whose `init` runs claims `mask` for its own record (the handle is record + 1).
fn claim(init: &mut Init, mask: u32) {
    let consumer = init.rec as u8 + 1;
    let core = init.core;
    subject::<Sequencer, _>(|s| {
        s.open(consumer).expect("open");
        s.skip_tracks(core, consumer, mask).expect("skip");
    });
}
fn a(init: &mut Init) {
    claim(init, 0b0101);
}
fn b(init: &mut Init) {
    claim(init, 0b0010);
}
/// The keys of `a` with another claim.
fn a2(init: &mut Init) {
    claim(init, 0b1000);
}
/// A record of a kind no service owns: the commit refuses it, and the claim of the module (none made) stays out.
fn stray_record(init: &mut Init) {
    init.record(0x7fff, &[0; 8]);
}

/// The service's own view: the tracks the interrupt skips.
fn state(core: &FakeCore) -> Vec<u32> {
    (0..MASK_BITS)
        .filter(|&t| !Silence::admits(core, t))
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

fn fixture(device: u32) -> Fixture {
    Fixture {
        name: "sequencer-skip",
        device,
        service: 0,
        kinds: &[],
        image: |_| {},
        state,
        a: module(0, a),
        b: module(1, b),
        a2: module(0, a2),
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
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    for p in ALL.iter() {
        provider_contract::<SequencerRecipe>(&fixture(p.id));
    }
}

/// The id of a profile that has the voice tracks the claims name (tracks 0 to 3).
fn with_tracks() -> u32 {
    ALL.iter()
        .find(|p| p.tracks > 3)
        .expect("a profile with tracks")
        .id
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
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    stubs::DEVICE.store(with_tracks(), std::sync::atomic::Ordering::SeqCst);
    file::dk_svc_start().expect("start");
    let open = |module: u32| {
        stubs::RUNNING.store(module, std::sync::atomic::Ordering::SeqCst);
        let mut h: *mut u8 = std::ptr::null_mut();
        // SAFETY: the context is only compared; `h` is writable
        assert_eq!(
            unsafe { builder::dk_sequencer_open(std::ptr::null_mut(), &mut h) },
            0
        );
        h
    };
    let (h1, h2) = (open(1), open(2));
    // SAFETY: handles from `open`
    unsafe {
        assert_eq!(relay(2), (CONTINUE, 0), "no claim: every track plays");
        stubs::RUNNING.store(1, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(builder::dk_sequencer_skip_tracks(h1, 1 << 2), 0);
        assert_eq!(
            relay(2),
            (CONSUMED, TrigBuild::NO_EVENT),
            "the claimed track gets no event"
        );
        assert_eq!(relay(3), (CONTINUE, 0));
        stubs::RUNNING.store(2, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(builder::dk_sequencer_skip_tracks(h2, 1 << 3), 0);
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
