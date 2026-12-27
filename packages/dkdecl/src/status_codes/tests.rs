use super::StatusCodes;

#[test]
fn one_code_in_two_tables_is_refused_with_both_names_and_tables() {
    let doc = "[a.status]\nE_ONE = { code = -1 }\n\n[b.status]\nE_TWO = { code = -1 }\n";
    let e = StatusCodes::check(doc).unwrap_err();
    assert_eq!(
        e,
        "status code -1 has two names: E_ONE in [a.status] and E_TWO in [b.status]"
    );
}
