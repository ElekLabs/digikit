use super::*;

#[test]
fn a_sequence_holds_an_effect_row_and_no_more() {
    let mut s = Sequence::new();
    for i in 0..SEQ_MAX as u32 {
        assert!(s.push(2, i, i));
    }
    assert!(!s.push(2, 99, 0));
    assert_eq!(s.n as usize, SEQ_MAX);
}

#[test]
fn mark_covers_the_steps_from_the_given_one() {
    let mut s = Sequence::new();
    s.push(1, 0, 1);
    s.push_undo(1, 1, 2, 3);
    let mut flag = 0u8;
    s.set_mark(&mut flag, 1);
    assert_eq!(s.steps[0].flags & STEP_MARK, 0);
    assert_eq!(s.steps[1].flags, STEP_UNDO | STEP_MARK);
}

#[test]
fn owned_bytes_are_little_endian_words() {
    match Stream::owned(0, 0x100, &[0x0102_0304, 5]).unwrap() {
        Stream::Owned { len, bytes, .. } => {
            assert_eq!(len, 8);
            assert_eq!(&bytes[..8], &[4, 3, 2, 1, 5, 0, 0, 0]);
        }
        _ => panic!(),
    }
    assert!(Stream::owned(0, 0, &[0; 8]).is_none());
}
