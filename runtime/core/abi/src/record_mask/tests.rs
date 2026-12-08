use super::*;

#[test]
fn it_holds_every_record_up_to_the_ceiling() {
    let mut m = RecordMask::EMPTY;
    assert!(m.is_empty());
    for rec in 0..REC_CEIL {
        assert!(!m.contains(rec));
        m.insert(rec);
        assert!(m.contains(rec), "record {rec}");
    }
    for rec in 0..REC_CEIL {
        m.remove(rec);
        assert!(!m.contains(rec));
    }
    assert!(m.is_empty());
}

#[test]
fn a_record_past_the_ceiling_is_never_in_it() {
    let mut m = RecordMask::EMPTY;
    m.insert(REC_CEIL);
    m.insert(REC_CEIL + 31);
    assert!(m.is_empty());
    assert!(!m.contains(REC_CEIL));
}

#[test]
fn first_is_the_lowest_record_across_words() {
    let mut m = RecordMask::EMPTY;
    m.insert(REC_CEIL - 1);
    assert_eq!(m.first(), Some(REC_CEIL - 1));
    m.insert(33);
    assert_eq!(m.first(), Some(33));
    m.insert(2);
    assert_eq!(m.first(), Some(2));
    m.remove(2);
    assert_eq!(m.first(), Some(33));
}

#[test]
fn records_beyond_eight_are_distinct_from_the_low_ones() {
    let mut m = RecordMask::EMPTY;
    m.insert(40);
    assert!(!m.contains(8) && !m.contains(40 - 32) && m.contains(40));
}
