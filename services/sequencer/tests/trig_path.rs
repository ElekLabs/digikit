//! The step-to-trig path on the host: a module loads and unloads through the suite's lifecycle, and a builder frame goes through the service file's relay hook over the file's state. The hook is the
//! Rust function of the file built for the host with the default feature (DT2), not the packed object (the host cannot run ColdFire code). It proves that a module's skip and mask reach the hook's answer
//! and are gone after the unload; it says nothing about the DN2 or Syntakt build.
use dkrt_abi::site_frame::{CONSUMED, CONTINUE, FRAME_BYTES};
use dkrt_service_suite::{manifest_of, OwnerGuard, Recipe, RowBuilder, ServiceRun, Wiring};
use dkrt_svc_sequencer::TrigBuild;
use dkrt_test_support::contract::Work;
use dkrt_test_support::contract::{locked, Lifecycle};
use dkrt_test_support::Provided;

mod fixture;
use file::device_profile::PROFILE;
pub use fixture::file::*;
use fixture::{file, ByDevice, SequencerFixture, A_RESTS, A_SHAPES};

struct Service;

impl Recipe for Service {
    type P = ByDevice;
    const WORK: Work = Work::Nothing("as SequencerFixture");
    const NAME: &'static str = "sequencer";
    fn parts(b: RowBuilder<ByDevice>) -> RowBuilder<ByDevice> {
        b
    }
}

/// Whether the trig of `step` on `track` plays: what the relay is told for the builder call. A skipped call is consumed with no event.
fn plays(track: u32, step: u32) -> bool {
    let mut frame = vec![0u32; FRAME_BYTES / 4];
    // the handler's pushes: a word, then track, pattern, kit, step and the rest
    frame.extend([0, track, 0, 0, step, 0, 0, 0]);
    // SAFETY: the buffer is a builder frame
    let word = unsafe { file::hooks::isr_build_trig_call(frame.as_mut_ptr(), 0) };
    match word {
        CONTINUE => true,
        CONSUMED => {
            assert_eq!(frame[0], TrigBuild::NO_EVENT, "d0 of a skipped call");
            false
        }
        other => panic!("the relay word {other}"),
    }
}

#[test]
fn the_hook_skips_and_rests_what_a_module_claims_until_it_unloads() {
    let _lock = locked();
    let manifest = manifest_of(env!("CARGO_MANIFEST_DIR"));
    let wiring = Wiring {
        row: file::dk_svc_row(),
        // only the suite's hook case uses the guard
        owner: OwnerGuard {
            start: || unreachable!(),
            stop: || unreachable!(),
            hold: |_| unreachable!(),
            refused: || unreachable!(),
        },
    };
    let run = ServiceRun::of::<SequencerFixture>(&manifest, PROFILE.id, wiring);
    let service = Lifecycle::<Provided<Service>>::new(&run.f);
    // track 0 is skipped by the module, step `A_RESTS` of `A_SHAPES` rests, track 1 is nobody's
    let trigs = || {
        [
            plays(0, 0),
            plays(A_SHAPES, A_RESTS),
            plays(A_SHAPES, 0),
            plays(1, A_RESTS),
        ]
    };
    assert_eq!(trigs(), [true; 4], "before a claim");
    assert_eq!(service.load(0, &run.f.a), 0);
    assert_eq!(trigs(), [false, false, true, true], "with the claims");
    service.unload(0);
    assert_eq!(trigs(), [true; 4], "after the unload");
}
