use super::*;
use crate::silence::Silence;
use dkrt_abi::site_frame::SiteFrame;
use dkrt_test_support::FakeCore;
use std::sync::Mutex;

/// The silence mask is one static per process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn trig(track: u32) -> TrigBuild {
    let mut b = std::vec![0u32; dkrt_abi::site_frame::FRAME_BYTES / 4];
    b.extend([0, track, 0, 0, 0, 0, 0, 0]);
    // SAFETY: the buffer is a builder frame
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    TrigBuild::from_frame(&f)
}

#[test]
fn a_trig_on_a_silenced_track_is_skipped_and_the_others_play() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    Silence::publish(&core, 1 << 2);
    assert_eq!(TrigPipeline::run(&core, &trig(2)), Verdict::Skip);
    assert_eq!(TrigPipeline::run(&core, &trig(3)), Verdict::Play);
    Silence::publish(&core, 0);
    assert_eq!(TrigPipeline::run(&core, &trig(2)), Verdict::Play);
}

#[test]
fn the_empty_stages_pass_the_trig_on() {
    let t = trig(0);
    assert_eq!(Change::apply(&t), Verdict::Play);
    assert_eq!(Repeat::apply(&t), Verdict::Play);
    assert_eq!(Create::apply(&t), Verdict::Play);
}
