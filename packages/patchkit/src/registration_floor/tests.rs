use super::*;
use crate::sdkgen::minor_runtime;

#[test]
fn a_file_with_none_of_the_features_declares_no_floor() {
    assert_eq!(RegistrationFloor::default().runtime(), 0);
}

#[test]
fn the_processor_part_floor_is_at_least_the_minors_and_above_service_registration() {
    let processor = RegistrationFloor {
        processor_part: true,
        ..Default::default()
    };
    // sdk.toml: processor_part is on the current MINOR and rises above its first version only with a PATCH that adds a part
    assert!(processor.runtime() >= minor_runtime());
    let both = RegistrationFloor {
        registers_service: true,
        processor_part: true,
        ..Default::default()
    };
    assert!(service_registration_runtime() > 0);
    assert_eq!(both.runtime(), processor_part_runtime());
    assert!(both.runtime() > service_registration_runtime());
}

#[test]
fn the_resident_query_floor_wins_over_service_registration_and_the_processor_part_over_it() {
    let query = RegistrationFloor {
        query_export: true,
        registers_service: true,
        ..Default::default()
    };
    assert_eq!(query.runtime(), resident_query_runtime());
    let all = RegistrationFloor {
        processor_part: true,
        ..query
    };
    assert_eq!(
        all.runtime(),
        resident_query_runtime().max(processor_part_runtime())
    );
}
