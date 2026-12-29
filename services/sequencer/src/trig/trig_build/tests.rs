use super::*;

/// A frame with d0 = 77, then the stub's slot and the seven builder arguments the handler pushed, no return address (pattern and step set to values the decoding must not take for the track).
fn frame(track: u32) -> std::vec::Vec<u32> {
    let mut b = std::vec![0u32; dkrt_abi::site_frame::FRAME_BYTES / 4];
    b[0] = 77;
    b.extend([0, track, 0x4316_0000, 0xc0de, 12, 0, 0, 0]);
    b
}

#[test]
fn the_track_is_the_word_at_the_stack_pointer_of_the_call_site() {
    let mut b = frame(5);
    // SAFETY: the buffer is a builder frame
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    let t = TrigBuild::from_frame(&f);
    assert_eq!(t.track(), 5);
}

#[test]
fn the_step_is_the_low_byte_of_the_fourth_word_and_the_pass_is_set_by_the_caller() {
    let mut b = frame(5);
    let at = b.len() - 8;
    b[at + 4] = 0x1_0000 | 37;
    // SAFETY: the buffer is a builder frame
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    let t = TrigBuild::from_frame(&f);
    assert_eq!((t.track(), t.step(), t.pass()), (5, 37, 0));
    assert_eq!(t.at_pass(9).pass(), 9);
}
