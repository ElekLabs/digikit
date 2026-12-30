use super::*;

#[test]
fn words_past_the_capacity_are_counted_not_written() {
    let mut buf = [0u32; 2];
    let mut s = WordSink::new(&mut buf);
    assert!(s.push(7) && s.push(8));
    assert!(!s.push(9));
    assert_eq!((s.words(), s.dropped()), (&[7, 8][..], 1));
}
