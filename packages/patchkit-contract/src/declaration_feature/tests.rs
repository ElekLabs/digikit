use super::DeclarationFeature::{Depends, KeepsLevel, Offered, Retired, SettingWord, Stepped};
use super::*;

fn version(major: u32, minor: u32, patch: u32) -> u32 {
    major << 16 | minor << 8 | patch
}

#[test]
fn no_feature_needs_no_version() {
    let none = DeclarationFeatures::default();
    assert_eq!((none.runtime(), none.machines()), (0, 0));
}

#[test]
fn each_feature_needs_the_versions_that_first_take_it() {
    // released versions: the first release of the MINOR takes each field in the runtime, and machines 0.15.1 acts on the lists
    let lists = (version(0, 22, 0), version(0, 15, 1));
    for (feature, needs) in [
        (SettingWord, (version(0, 22, 0), 0)),
        (Offered, lists),
        (Retired, lists),
        (Depends, lists),
        (KeepsLevel, lists),
        (Stepped, (version(0, 22, 1), 0)),
    ] {
        let one: DeclarationFeatures = [feature].into_iter().collect();
        assert_eq!((one.runtime(), one.machines()), needs, "{feature:?}");
    }
}

#[test]
fn a_stepped_knob_needs_the_fx_service_that_smooths_the_others() {
    let stepped: DeclarationFeatures = [Stepped].into_iter().collect();
    assert_eq!(stepped.fx(), version(0, 11, 1));
}

#[test]
fn two_features_need_the_newer_of_their_versions() {
    let both: DeclarationFeatures = [KeepsLevel, SettingWord].into_iter().collect();
    assert_eq!(
        (both.runtime(), both.machines()),
        (version(0, 22, 0), version(0, 15, 1))
    );
}
