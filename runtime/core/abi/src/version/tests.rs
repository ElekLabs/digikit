use super::*;

/// (provided, minimum, accepted): in 0.x the minor must be equal and the patch not older, from 1.0 the major equal and not older.
#[test]
fn a_service_need_is_met_by_the_rule_of_its_scale() {
    const TABLE: [(u32, u32, bool); 11] = [
        (0x000803, 0x000800, true),
        (0x000800, 0x000800, true),
        (0x000900, 0x000800, false),
        (0x000800, 0x000803, false),
        (0x000700, 0x000800, false),
        (0x010200, 0x010000, true),
        (0x010200, 0x010200, true),
        (0x010100, 0x010200, false),
        (0x020000, 0x010000, false),
        (0x000900, 0x010000, false),
        (0x010000, 0x000800, false),
    ];
    for (provided, minimum, accepted) in TABLE {
        assert_eq!(
            version_satisfies(provided, minimum),
            accepted,
            "{provided:#08x} against {minimum:#08x}"
        );
    }
}

#[test]
fn a_need_of_zero_is_any_version_and_any_other_is_met_by_the_service_rule() {
    assert!(provider_meets(0x010200, 0x010100));
    assert!(!provider_meets(0x020000, 0x010100));
    assert!(!provider_meets(0x010000, 0x010100));
    assert!(provider_meets(0x000803, 0x000800));
    assert!(!provider_meets(0x000900, 0x000800));
    assert!(provider_meets(0x010200, 0));
    assert!(provider_meets(0x000100, 0));
}

#[test]
fn only_a_newer_minimum_than_the_core_refuses() {
    assert!(core_meets(0x000900, 0));
    assert!(core_meets(0x000900, 0x000700));
    assert!(core_meets(0x000900, 0x000900));
    assert!(!core_meets(0x000900, 0x000901));
    assert!(
        core_meets(0x010000, 0x000900),
        "a core of another major still meets an older floor"
    );
}
