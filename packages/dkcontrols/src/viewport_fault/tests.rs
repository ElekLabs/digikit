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
