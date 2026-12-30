use super::*;
use dkrt_sdk::proto::E_SET_FULL;

#[test]
fn a_status_and_its_refusal_map_both_ways() {
    for r in [
        Refusal::NoProject,
        Refusal::Scope,
        Refusal::Store(E_SET_FULL),
    ] {
        assert_eq!(Refusal::of_status(r.status()), Err(r));
    }
    assert_eq!(Refusal::of_status(0), Ok(0));
    assert_eq!(Refusal::of_status(7), Ok(7));
    assert_eq!(Refusal::status_of(Ok(7)), 7);
}
