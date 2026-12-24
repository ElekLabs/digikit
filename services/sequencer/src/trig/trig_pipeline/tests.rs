use super::*;
use crate::TURN;
use dkrt_abi::site_frame::{SiteFrame, FRAME_BYTES};
use dkrt_test_support::FakeCore;

fn trig(track: u32, step: u32, pass: u32) -> TrigBuild {
    let mut b = std::vec![0u32; FRAME_BYTES / 4];
    b.extend([0, track, 0, 0, step, 0, 0, 0]);
    // SAFETY: the buffer is a builder frame
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    TrigBuild::from_frame(&f).at_pass(pass)
}

#[test]
fn a_trig_on_a_rested_step_is_skipped_and_the_rest_play() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    Silence::publish(&core, 0);
    StepMasks::clear_all(&core);
    assert_eq!(
        TrigPipeline::run(&core, &trig(1, 3, 5)),
        Verdict::Play,
        "no mask: everything plays"
    );
    let mut mask = [0u8; 16];
    mask[0] = 0b1000;
    StepMasks::publish(&core, 1, 5, mask, 0);
    assert_eq!(TrigPipeline::run(&core, &trig(1, 3, 5)), Verdict::Play);
    assert_eq!(TrigPipeline::run(&core, &trig(1, 4, 5)), Verdict::Skip);
    assert_eq!(
        TrigPipeline::run(&core, &trig(2, 4, 5)),
        Verdict::Play,
        "another track"
    );
    StepMasks::clear_all(&core);
}
