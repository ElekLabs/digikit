use super::*;
use crate::declaration_feature::DeclarationFeature;
use crate::sdkgen::{
    declaration_tables_runtime, device_knobs_part_runtime, large_arena_runtime, minor_runtime,
    action_numbers_runtime, module_bindings_runtime, module_exports_runtime, parameters_part_runtime,
};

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
    // sdk/decl: processor_part is on the current MINOR and rises above its first version only with a PATCH that adds a part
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
fn a_content_module_with_exports_declares_the_exports_floor_on_the_current_minor() {
    let exports = RegistrationFloor {
        module_exports: true,
        ..Default::default()
    };
    assert_eq!(exports.runtime(), module_exports_runtime());
    assert!(exports.runtime() >= minor_runtime());
    let all = RegistrationFloor {
        query_export: true,
        processor_part: true,
        ..exports
    };
    assert_eq!(
        all.runtime(),
        resident_query_runtime()
            .max(processor_part_runtime())
            .max(module_exports_runtime())
    );
}

#[test]
fn a_file_with_an_identity_entry_declares_the_floor_of_the_entry() {
    let identity = RegistrationFloor {
        module_identity: true,
        ..Default::default()
    };
    assert_eq!(identity.runtime(), module_exports_runtime());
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

#[test]
fn a_module_with_default_bindings_needs_the_runtime_that_reads_them_not_just_one_with_exports() {
    let floor = RegistrationFloor {
        module_exports: true,
        module_bindings: true,
        ..Default::default()
    };
    assert_eq!(floor.runtime(), module_bindings_runtime());
}

#[test]
fn declaration_tables_require_the_runtime_and_each_service_of_what_is_declared() {
    let tables = RegistrationFloor {
        declaration_tables: true,
        module_exports: true,
        ..Default::default()
    };
    assert_eq!(tables.runtime(), declaration_tables_runtime());
    let names = |machines, effects| {
        declaration_needs(machines, effects, DeclarationFeatures::default())
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(false, false), Vec::<&str>::new());
    assert_eq!(names(true, false), ["machines"]);
    assert_eq!(names(false, true), ["fx"]);
}

#[test]
fn only_a_file_that_no_small_arena_can_hold_declares_the_large_arena_floor() {
    // a load that takes the whole small arena still fits it
    assert!(!needs_large_arena(SMALL_ARENA_BYTES));
    assert!(needs_large_arena(SMALL_ARENA_BYTES + 1));
    let large = RegistrationFloor {
        large_arena: true,
        ..Default::default()
    };
    assert_eq!(large.runtime(), large_arena_runtime());
}

#[test]
fn a_file_with_the_knob_store_part_needs_a_runtime_that_asks_it() {
    let knobs = RegistrationFloor {
        device_knobs_part: true,
        ..Default::default()
    };
    // a runtime before the floor refuses the file as it does any file that needs a later one
    assert_eq!(knobs.runtime(), device_knobs_part_runtime());
    assert!(knobs.runtime() >= parameters_part_runtime());
}

#[test]
fn a_numbered_action_needs_the_runtime_that_reads_its_count() {
    let floor = RegistrationFloor {
        module_exports: true,
        action_numbers: true,
        ..Default::default()
    };
    assert_eq!(floor.runtime(), action_numbers_runtime());
}

#[test]
fn a_feature_of_the_tables_raises_the_runtime_and_the_machines_service() {
    let features: DeclarationFeatures = [DeclarationFeature::Retired].into_iter().collect();
    let floor = RegistrationFloor {
        declaration_tables: true,
        declaration_features: features,
        ..Default::default()
    };
    assert_eq!(floor.runtime(), features.runtime());
    assert!(floor.runtime() >= declaration_tables_runtime());
    let needs: Vec<_> = declaration_needs(true, false, features).collect();
    assert_eq!(needs, [("machines", features.machines())]);
}

#[test]
fn a_stepped_knob_raises_the_fx_service_of_a_module_with_effects() {
    let features: DeclarationFeatures = [DeclarationFeature::Stepped].into_iter().collect();
    let needs: Vec<_> = declaration_needs(false, true, features).collect();
    assert_eq!(needs, [("fx", features.fx())]);
}
