use super::*;
use patchkit_contract::flash_floor::FlashFloor;

#[test]
fn the_package_is_found_with_and_without_facts() {
    for facts in [Some("{}"), None] {
        let sealed = seal(0x1507, facts, b"DKSPbody");
        assert_eq!(package_of(&sealed), Some(&b"DKSPbody"[..]));
    }
}

#[test]
fn the_facts_are_the_packages_table_and_each_devices_revision() {
    let record = FlashFloor {
        revision: 3,
        ..FlashFloor::default()
    };
    let floors = FlashFloors::from([("dt2".to_string(), record)]);
    let read: PackageFacts = serde_json::from_str(&facts(&floors, (5, 14)).unwrap()).unwrap();
    assert_eq!(read.table, (5, 14));
    assert_eq!(read.revision["dt2"], 3);
}
