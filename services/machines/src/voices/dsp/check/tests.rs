use super::*;

/// Voice rows with row `row` owned by module record `rec`.
fn own(v: &mut Voices, rec: usize, row: usize) {
    v.rows.reset(row, rec as u8 + 1, 7, 0);
    v.rows.set_mod_rows(rec, v.rows.mod_rows(rec) | (1 << row));
}

fn used(recs: &[usize]) -> RecordMask {
    let mut m = RecordMask::EMPTY;
    for &r in recs {
        m.insert(r);
    }
    m
}

/// The module records past the eighth are as good as the first: a voice row owned by record 40 agrees with the used set that holds it, and the table check names record 40 when the
/// set lacks it or the row loses its owner.
#[test]
fn a_row_of_a_module_past_the_eighth_agrees_with_the_used_set_that_holds_it() {
    let mut v = Voices::new();
    own(&mut v, 40, 3);
    own(&mut v, 2, 5);
    let mut out = TableFault::default();
    assert_eq!(v.table_check(&used(&[2, 40]), &mut out), 0);
}

#[test]
fn an_owner_past_the_eighth_that_is_not_used_is_named_by_its_record() {
    let mut v = Voices::new();
    own(&mut v, 40, 3);
    let mut out = TableFault::default();
    assert_eq!(v.table_check(&used(&[2]), &mut out), 1);
    assert_eq!((out.module, out.a, out.b), (40, 3, 41));
}

#[test]
fn a_row_bit_of_a_module_past_the_eighth_without_the_owner_is_named_by_its_record() {
    let mut v = Voices::new();
    own(&mut v, 40, 3);
    v.rows.reset(3, 0, FREE_TYPE, 0);
    let mut out = TableFault::default();
    assert_eq!(v.table_check(&used(&[40]), &mut out), 2);
    assert_eq!(out.module, 40);
}

/// The mismatches between the rows and the module records, each named by (record, row, the row's owner).
#[test]
fn the_table_check_accepts_a_consistent_table_and_a_placeholder_and_names_each_kind_of_mismatch() {
    const REC: usize = 3;
    let mut v = Voices::new();
    own(&mut v, REC, 1);
    let check = |v: &Voices, recs: &[usize]| {
        let mut f = TableFault::default();
        let r = v.table_check(&used(recs), &mut f);
        (r, f)
    };
    let fault = |module: usize, a: u32, b: u32| TableFault {
        module: module as u32,
        a,
        b,
    };
    assert_eq!(check(&v, &[REC]).0, 0);
    // a placeholder has no record and no bit
    v.rows.reset(2, PLACEHOLDER_OWNER, 18, 0);
    assert_eq!(check(&v, &[REC]).0, 0);
    // an owned row of a record that is not used
    let (r, f) = check(&v, &[]);
    assert_ne!(r, 0);
    assert_eq!(f, fault(REC, 1, REC as u32 + 1));
    // an owned row whose record has no bit for it
    v.rows.set_mod_rows(REC, 0);
    let (r, f) = check(&v, &[REC]);
    assert_ne!(r, 0);
    assert_eq!(f, fault(REC, 1, REC as u32 + 1));
    // a bit for a row that nobody owns
    v.rows.set_mod_rows(REC, 1 << 1 | 1 << 3);
    let (r, f) = check(&v, &[REC]);
    assert_ne!(r, 0);
    assert_eq!(f, fault(REC, 3, 0));
    // a bit past the table
    v.rows.set_mod_rows(REC, 1 << 1 | 1 << 20);
    let (r, f) = check(&v, &[REC]);
    assert_ne!(r, 0);
    assert_eq!(f, fault(REC, 20, 0xff));
    // a record that is not used holds rows
    v.rows.set_mod_rows(REC, 1 << 1);
    v.rows.set_mod_rows(5, 1 << 3);
    assert_ne!(check(&v, &[REC]).0, 0);
    // an owner past the records
    v.rows.set_mod_rows(5, 0);
    v.rows.reset(3, 200, 7, 0);
    let (r, f) = check(&v, &[REC]);
    assert_ne!(r, 0);
    assert_eq!(f, fault(0, 3, 200));
}
