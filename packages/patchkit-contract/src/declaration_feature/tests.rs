use super::DeclarationFeature::{Depends, KeepsLevel, Offered, Retired, SettingWord};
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
    // released versions: runtime 0.21.11 refuses or does not see each field from `offered` on
    let lists = (version(0, 21, 12), version(0, 15, 1));
    for (feature, needs) in [
        (SettingWord, (version(0, 21, 11), 0)),
        (Offered, lists),
        (Retired, lists),
        (Depends, lists),
        (KeepsLevel, lists),
    ] {
        let one: DeclarationFeatures = [feature].into_iter().collect();
        assert_eq!((one.runtime(), one.machines()), needs, "{feature:?}");
    }
}

#[test]
fn two_features_need_the_newer_of_their_versions() {
    let both: DeclarationFeatures = [KeepsLevel, SettingWord].into_iter().collect();
    assert_eq!(
        (both.runtime(), both.machines()),
        (version(0, 21, 12), version(0, 15, 1))
    );
}
