use super::*;
use dkrt_abi::REC_CEIL;

#[test]
fn an_empty_body_is_no_request_and_the_flags_are_optional() {
    assert_eq!(ModulesRequest::parse(&[]), None);
    let r = ModulesRequest::parse(&[3]).unwrap();
    assert_eq!((r.start, r.services, r.kinds), (3, false, false));
    let r = ModulesRequest::parse(&[0, 3]).unwrap();
    assert_eq!((r.start, r.services, r.kinds), (0, true, true));
}

#[test]
fn the_old_form_lists_the_first_eight_modules_and_the_services_at_the_old_base() {
    let plain = ModulesRequest::parse(&[0]).unwrap();
    assert!(plain.lists(SERVICE_RECORD_BASE - 1));
    assert!(
        !plain.lists(SERVICE_RECORD_BASE),
        "a module record past the eighth is not in it"
    );
    assert!(!plain.lists(REC_CEIL - 1));
    assert!(!plain.lists(PROVIDER_BASE), "no services without the flag");
    let with = ModulesRequest::parse(&[0, 1]).unwrap();
    assert!(with.lists(PROVIDER_BASE + 2));
    assert_eq!(with.wire_index(PROVIDER_BASE + 2), SERVICE_RECORD_BASE + 2);
    assert_eq!(with.wire_index(5), 5);
    assert!(!with.has_kinds());
}

#[test]
fn the_kinds_form_lists_every_record_by_its_record_number() {
    let r = ModulesRequest::parse(&[0, 3]).unwrap();
    assert!(r.has_kinds());
    for rec in [
        0,
        SERVICE_RECORD_BASE,
        REC_CEIL - 1,
        PROVIDER_BASE,
        PROVIDER_BASE + 11,
    ] {
        assert!(r.lists(rec), "record {rec}");
        assert_eq!(r.wire_index(rec), rec);
    }
    let modules_only = ModulesRequest::parse(&[0, 2]).unwrap();
    assert!(modules_only.lists(REC_CEIL - 1) && !modules_only.lists(PROVIDER_BASE));
}

#[test]
fn a_page_starts_at_a_wire_index() {
    let r = ModulesRequest::parse(&[20, 3]).unwrap();
    assert!(!r.on_page(19) && r.on_page(20) && r.on_page(REC_CEIL - 1) && r.on_page(PROVIDER_BASE));
    // the old form pages the services by their old index
    let old = ModulesRequest::parse(&[(SERVICE_RECORD_BASE + 1) as u8, 1]).unwrap();
    assert!(!old.on_page(PROVIDER_BASE) && old.on_page(PROVIDER_BASE + 1));
    assert!(!old.on_page(3), "a module before the start");
}

#[test]
fn only_bit_2_asks_for_the_package_identity() {
    assert!(ModulesRequest::parse(&[255, 4]).unwrap().has_identity());
    assert!(!ModulesRequest::parse(&[0, 3]).unwrap().has_identity());
}
