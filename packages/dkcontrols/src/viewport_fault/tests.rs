use super::*;

#[test]
fn each_cause_is_news_once() {
    let mut f = ViewportFaults::new();
    assert!(f.first(ViewportFault::Null));
    assert!(!f.first(ViewportFault::Null));
    assert!(f.first(ViewportFault::Uninitialised));
    assert!(f.first(ViewportFault::NewerVersion));
    assert!(!f.first(ViewportFault::Uninitialised));
}

#[test]
fn a_status_names_its_fault_and_back() {
    for f in [
        ViewportFault::Null,
        ViewportFault::Uninitialised,
        ViewportFault::NewerVersion,
    ] {
        assert_eq!(ViewportFault::of_status(f.status()), Some(f));
    }
    assert_eq!(ViewportFault::of_status(0), None);
    assert_eq!(ViewportFault::of_status(1), None);
    assert_eq!(ViewportFault::of_status(-4), None);
}
