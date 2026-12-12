//! The trig pipeline through the crate's public surface: the silence mask a module publishes decides the verdict of a builder call.
use dkrt_abi::site_frame::{SiteFrame, FRAME_BYTES};
use dkrt_svc_sequencer::{Silence, TrigBuild, TrigPipeline, Verdict};
use dkrt_test_support::FakeCore;

fn trig(track: u32) -> TrigBuild {
    let mut b = vec![0u32; FRAME_BYTES / 4];
    b.extend([0, track, 0, 0, 0, 0, 0, 0]);
    // SAFETY: the buffer is a builder frame
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    TrigBuild::from_frame(&f)
}

#[test]
fn a_trig_on_a_silenced_track_is_skipped_and_the_others_play() {
    let core = FakeCore::new();
    Silence::publish(&core, 1 << 2);
    assert_eq!(TrigPipeline::run(&core, &trig(2)), Verdict::Skip);
    assert_eq!(TrigPipeline::run(&core, &trig(3)), Verdict::Play);
    Silence::publish(&core, 0);
    assert_eq!(TrigPipeline::run(&core, &trig(2)), Verdict::Play);
}
