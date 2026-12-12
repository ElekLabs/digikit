use super::*;
use dkrt_abi::site_frame::SiteFrame;

fn trig(track: u32) -> TrigBuild {
    let mut b = std::vec![0u32; dkrt_abi::site_frame::FRAME_BYTES / 4];
    b.extend([0, track, 0, 0, 0, 0, 0, 0]);
    // SAFETY: the buffer is a builder frame
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    TrigBuild::from_frame(&f)
}

#[test]
fn the_empty_stages_pass_the_trig_on() {
    let t = trig(0);
    assert_eq!(Change::apply(&t), Verdict::Play);
    assert_eq!(Repeat::apply(&t), Verdict::Play);
    assert_eq!(Create::apply(&t), Verdict::Play);
}
