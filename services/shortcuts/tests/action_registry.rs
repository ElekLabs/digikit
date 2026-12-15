//! `ActionRegistry`: the actions of the loaded modules, found by module and id.
use dkheader::{name_hash, ActionItem};
use dkrt_sdk::E_TABLE_FULL;
use dkrt_svc_shortcuts::actions::{Action, ActionRegistry, MAX_ACTIONS};

fn action(owner: u8, name: &str) -> Action {
    let item = ActionItem::new(name_hash(name), 0x100, "LABEL", 1, 0, 0).unwrap();
    Action::of(owner, &item, None, None)
}

#[test]
fn an_action_is_found_by_its_module_and_id_and_a_module_removes_only_its_own() {
    let mut r = ActionRegistry::new();
    assert!(r.is_empty());
    r.register(action(1, "page")).unwrap();
    r.register(action(2, "page")).unwrap();
    r.register(action(2, "solo")).unwrap();
    assert_eq!(r.len(), 3);
    assert_eq!(r.find(1, name_hash("page")).unwrap().owner(), 1);
    assert_eq!(r.find(2, name_hash("page")).unwrap().owner(), 2);
    assert!(r.find(1, name_hash("solo")).is_none(), "solo is module 2's");
    assert!(
        r.find(0, name_hash("page")).is_none(),
        "owner 0 is a free entry"
    );
    r.remove(2);
    assert_eq!(r.len(), 1);
    assert!(r.find(2, name_hash("solo")).is_none());
    assert!(r.find(1, name_hash("page")).is_some());
    // a module that is not there removes nothing
    r.remove(9);
    assert_eq!(r.len(), 1);
}

#[test]
fn a_full_registry_refuses_the_next_action_and_takes_one_again_after_a_removal() {
    let mut r = ActionRegistry::new();
    for i in 0..MAX_ACTIONS {
        r.register(action(1 + (i % 4) as u8, &format!("a{i}")))
            .unwrap();
    }
    assert_eq!(r.register(action(5, "late")), Err(E_TABLE_FULL));
    assert!(r.find(5, name_hash("late")).is_none());
    r.remove(1);
    assert_eq!(r.register(action(5, "late")), Ok(()));
}

#[test]
fn a_registered_action_keeps_what_its_module_declared() {
    let mut r = ActionRegistry::new();
    let v = ActionItem::new(name_hash("density"), 0x140, "DENSITY", 2, -4, 32).unwrap();
    r.register(Action::of(3, &v, None, None)).unwrap();
    let a = r.find(3, name_hash("density")).unwrap();
    assert!(!a.is_trigger());
    assert_eq!(a.range(), (-4, 32));
    assert_eq!(&a.label()[..7], b"DENSITY");
    assert_eq!(a.label()[7], 0);
}
