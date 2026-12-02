use super::*;
use dkheader::name_hash;

#[test]
fn the_runtime_and_its_built_in_services_are_the_floor() {
    let set = PlatformSet::runtime();
    let has = |n: &str| set.apis().iter().any(|a| a.name() == name_hash(n));
    assert!(has("runtime") && has("ui"));
    assert!(set
        .apis()
        .iter()
        .all(|a| a.version() == dkrt_sdk::RUNTIME_VERSION));
    // a service a `.dks` provides is no capability of the image
    assert!(!has("fx") && !has("machines"));
}

#[test]
fn an_entry_adds_each_platform_module_at_its_version_and_a_torn_count_adds_only_what_fits() {
    let words = [
        2u32,
        name_hash("core/usb-bulk"),
        0x000f01,
        name_hash("core/input"),
        0x000f00,
    ];
    let mut set = PlatformSet::runtime();
    let floor = set.apis().len();
    unsafe { set.add_entry(words.as_ptr()) };
    assert_eq!(set.apis().len(), floor + 2);
    let usb = set
        .apis()
        .iter()
        .find(|a| a.name() == name_hash("core/usb-bulk"))
        .unwrap();
    assert_eq!(usb.version(), 0x000f01);
    // a count far past the room stops at the room: nothing is read past it
    let many = [u32::MAX; 1 + 2 * PLATFORM_MAX];
    let mut full = PlatformSet::runtime();
    unsafe { full.add_entry(many.as_ptr()) };
    assert_eq!(full.apis().len(), PLATFORM_MAX);
}
