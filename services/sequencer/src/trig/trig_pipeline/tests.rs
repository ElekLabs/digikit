use super::*;
use crate::shaping::track_shaping::TrackShaping;
use crate::skipping::track_skips::TrackSkips;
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
fn a_trig_on_a_silenced_track_is_skipped_and_the_others_play() {
    let core = FakeCore::new();
    let state = TrigState::new();
    let run = |track| TrigPipeline::run(&core, &state, &trig(track, 0, 0));
    let mut skips = TrackSkips::new();
    skips.open(1).unwrap();
    skips.skip(state.silence(), &core, 1, 1 << 2).unwrap();
    assert_eq!(run(2), Verdict::Skip);
    assert_eq!(run(3), Verdict::Play);
    skips.skip(state.silence(), &core, 1, 0).unwrap();
    assert_eq!(run(2), Verdict::Play);
}

#[test]
fn a_trig_on_a_rested_step_is_skipped_and_the_rest_play() {
    let core = FakeCore::new();
    let state = TrigState::new();
    let run = |track, step| TrigPipeline::run(&core, &state, &trig(track, step, 5));
    assert_eq!(run(1, 3), Verdict::Play, "no mask: everything plays");
    let mut mask = [0u8; 16];
    mask[0] = 0b1000;
    TrackShaping::new(state.owners(), state.masks(), state.clock()).mask(&core, 1, 5, mask, 0);
    assert_eq!(run(1, 3), Verdict::Play);
    assert_eq!(run(1, 4), Verdict::Skip);
    assert_eq!(run(2, 4), Verdict::Play, "another track");
}
