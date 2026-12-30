use super::*;
use patchkit_contract::core_list::{CoreList, CoreLists};

#[test]
fn the_package_is_found_with_and_without_facts() {
    for facts in [Some("{}"), None] {
        let sealed = seal(0x1507, facts, b"DKSPbody");
        assert_eq!(package_of(&sealed), Some(&b"DKSPbody"[..]));
    }
}

#[test]
fn the_facts_are_each_devices_cores() {
    let record = CoreList {
        cores: vec!["0.21.7".into()],
        ..CoreList::default()
    };
    let lists = CoreLists::from([("dt2".to_string(), record)]);
    let read: PackageFacts = serde_json::from_str(&facts(&lists).unwrap()).unwrap();
    assert_eq!(read.cores["dt2"], ["0.21.7"]);
}
