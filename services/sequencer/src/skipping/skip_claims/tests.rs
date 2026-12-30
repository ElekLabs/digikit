use super::*;

fn opened(consumers: &[(u8, u16)]) -> SkipClaims {
    let mut c = SkipClaims::new();
    for &(consumer, mask) in consumers {
        c.open(consumer).unwrap();
        c.set(consumer, mask).unwrap();
    }
    c
}

#[test]
fn a_track_is_skipped_while_any_consumer_holds_it() {
    let mut c = opened(&[(1, 0b0101), (2, 0b0110)]);
    assert_eq!(c.combined(), 0b0111, "the union of the masks");
    c.set(1, 0).unwrap();
    assert_eq!(c.combined(), 0b0110, "consumer 2 still holds its tracks");
    c.release(2);
    assert_eq!(c.combined(), 0);
}

#[test]
fn a_new_mask_replaces_the_consumers_earlier_one() {
    let mut c = opened(&[(1, 0b1000)]);
    c.set(1, 0b0001).unwrap();
    assert_eq!(c.combined(), 0b0001);
}

#[test]
fn opening_again_keeps_the_mask() {
    let mut c = opened(&[(1, 0b1000)]);
    c.open(1).unwrap();
    assert_eq!(c.combined(), 0b1000);
}

#[test]
fn a_consumer_with_no_row_cannot_set() {
    let mut c = SkipClaims::new();
    assert_eq!(c.set(1, 1), Err(E_CONTRACT));
    assert_eq!(c.set(0, 1), Err(E_CONTRACT));
    assert_eq!(c.combined(), 0);
}

#[test]
fn release_is_idempotent_touches_only_its_consumer_and_closes_the_row() {
    let mut c = opened(&[(1, 1 << 3), (2, 1 << 4)]);
    c.release(1);
    c.release(1);
    assert_eq!(c.combined(), 1 << 4);
    assert_eq!(c.set(1, 1), Err(E_CONTRACT), "the row is closed");
}

#[test]
fn a_full_table_refuses_a_new_consumer_until_a_row_is_released() {
    let mut c = SkipClaims::new();
    for h in 1..=HOLDERS as u8 {
        c.open(h).unwrap();
    }
    let extra = HOLDERS as u8 + 1;
    assert_eq!(c.open(extra), Err(E_DECL_FULL));
    c.release(1);
    assert_eq!(c.open(extra), Ok(()), "a freed row is reused");
}
