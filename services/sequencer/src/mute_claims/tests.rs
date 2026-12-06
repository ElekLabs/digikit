use super::*;

#[test]
fn a_track_is_muted_while_any_holder_holds_it() {
    let mut c = MuteClaims::new();
    c.set(1, 0, true).unwrap();
    c.set(2, 0, true).unwrap();
    c.set(1, 0, false).unwrap();
    assert!(c.merged().is_muted(0), "holder 2 still holds it");
    c.release(2);
    assert!(!c.merged().is_muted(0));
}

#[test]
fn release_is_idempotent_and_touches_only_its_holder() {
    let mut c = MuteClaims::new();
    c.set(1, 3, true).unwrap();
    c.set(2, 4, true).unwrap();
    c.release(1);
    c.release(1);
    assert!(!c.merged().is_muted(3) && c.merged().is_muted(4));
}

#[test]
fn a_full_table_refuses_a_new_holder_but_not_an_unmute() {
    let mut c = MuteClaims::new();
    for h in 1..=HOLDERS as u8 {
        c.set(h, 0, true).unwrap();
    }
    assert_eq!(c.set(HOLDERS as u8 + 1, 1, true), Err(E_DECL_FULL));
    assert_eq!(c.set(HOLDERS as u8 + 1, 1, false), Ok(()));
    c.set(1, 0, false).unwrap();
    assert_eq!(
        c.set(HOLDERS as u8 + 1, 1, true),
        Ok(()),
        "a freed row is reused"
    );
}
