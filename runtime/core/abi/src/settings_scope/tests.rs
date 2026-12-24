use super::*;

#[test]
fn a_code_names_one_scope_and_zero_names_none() {
    assert_eq!(Scope::from_code(1), Ok(Scope::Project));
    assert_eq!(Scope::from_code(2), Ok(Scope::Device));
    assert_eq!(Scope::from_code(0), Err(Refusal::Scope));
    assert_eq!(Scope::from_code(3), Err(Refusal::Scope));
    assert_eq!(Scope::Device.code(), 2);
}
