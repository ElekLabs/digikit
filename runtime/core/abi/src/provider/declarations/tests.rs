use super::*;

#[test]
fn declarations_keep_order_and_refuse_past_the_bound() {
    let mut d = Declarations::new();
    d.resource(1, Limit::Fixed(4)).unwrap();
    d.resource(2, Limit::Init).unwrap();
    assert_eq!(d.resources(), [(1, Limit::Fixed(4)), (2, Limit::Init)]);
    for i in 0..MAX_ENTRIES as u32 {
        d.entry(i).unwrap();
    }
    assert_eq!(d.entry(99), Err(E_DECL_FULL));
    assert_eq!(d.entries().len(), MAX_ENTRIES);
}
