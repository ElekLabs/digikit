use super::*;
use dkrt_abi::site_frame::FRAME_BYTES;

/// A frame as the relay lays it out, with D3, D5 and the two stack words of the loop.
fn frame(track: u32, step: u32, layer: u32, value: u32) -> std::vec::Vec<u32> {
    let mut f = std::vec![0u32; FRAME_BYTES / 4];
    f[3] = track;
    f[5] = step;
    f.extend([0, layer, value]);
    f
}

#[test]
fn the_write_is_read_from_d3_d5_and_the_two_pushed_words() {
    let mut f = frame(11, 21, 2, 0x11);
    // SAFETY: the buffer is a frame with the loop's two stack words
    let sf = unsafe { SiteFrame::from_raw(f.as_mut_ptr()) };
    assert_eq!(LedWrite::from_frame(&sf), LedWrite::of(11, 21, 2, 0x11));
}

#[test]
fn put_replaces_the_value_and_not_the_layer() {
    let mut f = frame(0, 1, 2, 0x11);
    // SAFETY: the buffer is a frame with the loop's two stack words
    unsafe { LedWrite::put(f.as_mut_ptr(), 0x1a) };
    // SAFETY: as above
    let sf = unsafe { SiteFrame::from_raw(f.as_mut_ptr()) };
    let w = LedWrite::from_frame(&sf);
    assert_eq!((w.layer(), w.value()), (2, 0x1a));
    assert_eq!((w.track(), w.step()), (0, 1), "nothing else changed");
}
