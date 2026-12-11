extern crate std;
use super::*;

/// A frame as the relay lays it out: d0..d7 = 10..17, a0..a6 = 20..26, ccr = 30, target = 31, the stub's slot and three words of the site's stack.
fn buffer() -> std::vec::Vec<u32> {
    let mut b = std::vec::Vec::new();
    b.extend(10..18);
    b.extend(20..27);
    b.push(30);
    b.push(31);
    b.push(0xdead);
    b.extend([7, 8, 9]);
    b
}

#[test]
fn the_registers_and_the_stack_words_are_read_where_the_relay_wrote_them() {
    let mut b = buffer();
    // SAFETY: the buffer is a frame with three stack words
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    assert_eq!((f.d(DReg::D0), f.d(DReg::D7)), (10, 17));
    assert_eq!((f.a(AReg::A0), f.a(AReg::A6)), (20, 26));
    assert_eq!(f.ccr(), 30);
    assert_eq!(
        (f.stack_word(0), f.stack_word(2)),
        (7, 9),
        "word 0 is the word at the site's stack pointer"
    );
}

#[test]
fn a_return_writes_d0_and_gives_the_relay_word() {
    let mut b = buffer();
    // SAFETY: as above
    let mut f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    assert_eq!(f.finish(Action::Return(0)), 1);
    assert_eq!(f.d(DReg::D0), 0);
    assert_eq!(b[1], 11, "no neighbour changes");
}

#[test]
fn a_continue_gives_zero_and_leaves_the_frame_alone() {
    let mut b = buffer();
    let before = b.clone();
    // SAFETY: as above
    let mut f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    assert_eq!(f.finish(Action::Continue), 0);
    assert_eq!(b, before);
}

#[test]
fn a_consumed_writes_d0_and_gives_the_consumed_word() {
    let mut b = buffer();
    // SAFETY: as above
    let mut f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    assert_eq!(f.finish(Action::Consumed(0x55)), 2);
    assert_eq!(f.d(DReg::D0), 0x55);
    assert_eq!(
        (b[1], b[17]),
        (11, 0xdead),
        "no neighbour changes, the slot is the stub's"
    );
}

#[test]
fn a_retarget_writes_the_target_and_gives_the_retarget_word() {
    let mut b = buffer();
    // SAFETY: as above
    let mut f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    assert_eq!(f.finish(Action::Retarget(0x4000_1234)), 3);
    assert_eq!(
        (b[16], b[0], b[17]),
        (0x4000_1234, 10, 0xdead),
        "only the target word changes, d0 and the stub's slot stay"
    );
}
