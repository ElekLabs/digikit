//! The scan's `SCAN_NEED_UNMET` over the planner's own check: a module is flagged when a hard need names a service that the runtime does not provide and no
//! service file of the card carries the name. A service that is loaded, or on the card but not selected, counts as available.
use super::card_providers::needs_unmet;
use dkheader::{name_hash, HardNeeds, Need};
use dkrt_lifecycle::Api;

fn hard(name: &str) -> Need {
    Need {
        service: name_hash(name),
        min_version: 0,
        hard: true,
    }
}

fn needs(services: &[Need], platform: &[Need]) -> HardNeeds {
    HardNeeds::of(services, platform).unwrap()
}

#[test]
fn a_need_on_a_service_file_of_the_card_is_met_whether_it_is_loaded_or_not() {
    let card = [name_hash("lfo"), name_hash("shortcuts")];
    assert!(!needs_unmet(&needs(&[hard("lfo")], &[]), &card, &[]));
    assert!(!needs_unmet(&needs(&[hard("shortcuts")], &[]), &card, &[]));
}

#[test]
fn a_need_on_a_service_that_is_nowhere_is_flagged() {
    let card = [name_hash("lfo")];
    assert!(needs_unmet(&needs(&[hard("fx")], &[]), &card, &[]));
    assert!(needs_unmet(&needs(&[hard("fx")], &[]), &[], &[]));
}

#[test]
fn a_service_of_the_runtime_meets_the_need_without_a_file() {
    let core = [Api::new(name_hash("runtime"), 0x0001_0000)];
    assert!(!needs_unmet(&needs(&[hard("runtime")], &[]), &[], &core));
}

#[test]
fn an_optional_need_never_flags_the_module() {
    let soft = Need {
        hard: false,
        ..hard("fx")
    };
    assert!(!needs_unmet(&needs(&[soft], &[]), &[], &[]));
}

#[test]
fn one_unmet_need_among_met_ones_flags_the_module() {
    let card = [name_hash("lfo")];
    assert!(needs_unmet(
        &needs(&[hard("lfo"), hard("fx")], &[]),
        &card,
        &[]
    ));
}

#[test]
fn a_platform_capability_the_image_lacks_flags_the_module() {
    assert!(needs_unmet(&needs(&[], &[hard("core/usb-bulk")]), &[], &[]));
}

#[test]
fn a_version_the_card_service_may_lack_is_not_this_flags_reason() {
    // the file's version is not read by the scan: the planner tells it at the boot (`E_CONTRACT`), not as a missing service
    let need = Need {
        min_version: 0x0002_0000,
        ..hard("lfo")
    };
    assert!(!needs_unmet(&needs(&[need], &[]), &[name_hash("lfo")], &[]));
}
