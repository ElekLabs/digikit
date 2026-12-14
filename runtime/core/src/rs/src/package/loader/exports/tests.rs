use super::*;

#[test]
fn publish_resolve_and_withdraw_by_record() {
    let mut e = Exports::new();
    e.publish(14, 0xaa, 0x1000).unwrap();
    e.publish(14, 0xbb, 0x1010).unwrap();
    e.publish(15, 0xcc, 0x2000).unwrap();
    assert_eq!(
        (e.resolve(0xaa), e.resolve(0xcc), e.resolve(0xdd)),
        (Some(0x1000), Some(0x2000), None)
    );
    e.withdraw(14);
    assert_eq!(
        (e.resolve(0xaa), e.resolve(0xbb), e.resolve(0xcc), e.count()),
        (None, None, Some(0x2000), 1)
    );
    e.withdraw(14);
    assert_eq!(e.count(), 1);
}

#[test]
fn a_name_has_one_owner_and_the_table_has_a_limit() {
    let mut e = Exports::new();
    e.publish(14, 1, 0x10).unwrap();
    assert_eq!(e.publish(15, 1, 0x20), Err(E_PLAN_OWNER));
    assert_eq!(e.resolve(1), Some(0x10));
    let mut e = Exports::new();
    for i in 0..EXPORTS_MAX as u32 {
        e.publish(14, i + 1, i).unwrap();
    }
    assert_eq!(e.publish(15, 0x9999, 0), Err(E_TABLE_FULL));
}
