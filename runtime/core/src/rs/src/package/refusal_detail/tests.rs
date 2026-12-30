use super::*;

#[test]
fn the_word_keeps_rule_package_and_the_low_half_of_the_argument() {
    let d = RefusalDetail::new(RULE_NEED_UNMET, 3, 0xabcd_1234);
    assert_eq!(d.word(), 0x0103_1234);
    assert_eq!(
        (d.rule(), d.package(), d.arg()),
        (RULE_NEED_UNMET, 3, 0x1234)
    );
    assert_eq!(RefusalDetail::NONE.word(), 0);
}
