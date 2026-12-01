use super::*;

#[test]
fn a_short_is_the_fit_status_and_names_the_service_that_has_what_the_package_lacks_and_the_pool() {
    let why = Reason::Short(0x5e77, 0xb001);
    assert_eq!(why.code(), E_PLAN_FIT);
    assert_eq!(why.detail(), [0x5e77, 0xb001]);
    assert_eq!(Verdict::Refused(why).result(), E_PLAN_FIT);
}

#[test]
fn the_other_reasons_carry_the_service_in_their_detail_words() {
    assert_eq!(Reason::UnownedKind(5, 90).detail(), [5, 90]);
    assert_eq!(Reason::UnownedKind(5, 90).code(), E_PLAN_KIND);
    assert_eq!(Reason::DuplicateKey(5, 0x1234).detail(), [5, 0x1234]);
    assert_eq!(Reason::DuplicateKey(5, 0x1234).code(), E_PLAN_KEY);
    assert_eq!(Reason::NeedMissing(9).detail(), [9, 0]);
    assert_eq!(Reason::NeedMissing(9).code(), E_MISSING);
    assert_eq!(Reason::NeedVersion.code(), E_CONTRACT);
    // the device rule of the capacity stays until the ledger replaces it
    assert_eq!(
        (Reason::Fit(3).code(), Reason::Fit(3).detail()),
        (E_PLAN_FIT, [3, 0])
    );
}

#[test]
fn the_names_of_the_core_and_of_its_platform_pools_are_fixed_by_the_design() {
    assert_eq!(CORE, dkheader::name_hash("core"));
    assert_eq!(POOL_ARENA, dkheader::name_hash("arena"));
    // a site and a slot of one hash are two pools, and neither is the hash itself
    assert_ne!(site_pool(7), slot_pool(7));
    assert_ne!(site_pool(7), 7);
}

#[test]
fn a_table_pool_differs_from_a_site_and_a_slot_pool_of_the_same_name() {
    assert_ne!(table_pool(7), site_pool(7));
    assert_ne!(table_pool(7), slot_pool(7));
    assert_ne!(table_pool(7), 7);
}
