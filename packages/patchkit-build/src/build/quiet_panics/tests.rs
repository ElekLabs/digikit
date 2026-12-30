use super::*;

#[test]
fn only_the_reporting_functions_of_core_are_redirected() {
    for symbol in [
        "_RNvNtCsbJ998NhJNw8_4core9panicking18panic_bounds_check",
        "_RNvNtNtCsbJ998NhJNw8_4core5slice5index16slice_index_fail",
        "_RNvNvNtCsbJ998NhJNw8_4core5slice20copy_from_slice_impl17len_mismatch_fail",
        "_RNvNtNtCsbJ998NhJNw8_4core9panicking11panic_const23panic_const_div_by_zero",
        "_RINvNtCsbJ998NhJNw8_4core9panicking13assert_failedjjEB4_",
    ] {
        assert!(reports_a_panic(symbol), "{symbol}");
    }
    for symbol in [
        // a method of an impl, a generic instance that returns, and a function of another crate
        "_RNvXs_NtNtCsbJ998NhJNw8_4core5panic10panic_infoNtB4_9PanicInfoNtNtB8_3fmt7Display3fmt",
        "_RINvNtCsbJ998NhJNw8_4core3ptr13drop_in_placejEB4_",
        "_RNvCsgd1yFkIsQtl_7mycrate5panic",
        "_RNvNtCsbJ998NhJNw8_4core3fmt5write",
    ] {
        assert!(!reports_a_panic(symbol), "{symbol}");
    }
}
