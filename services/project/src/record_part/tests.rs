use super::*;
use dkrt_abi::core_api::ModuleFn;

unsafe extern "C" fn nothing(_: *mut u8, _: u32) {}

fn callback() -> ModuleCallback {
    callback_with(core::ptr::null_mut())
}

/// A callback of owner 1 (the host tests of the part never run it).
fn callback_with(arg: *mut u8) -> ModuleCallback {
    let core = dkrt_test_support::FakeCore::new();
    let f: ModuleFn = nothing;
    unsafe { ModuleCallback::of(&core, 1, f, arg) }.unwrap()
}

fn events(part: &mut RecordPart) -> std::vec::Vec<u32> {
    let mut seen = std::vec::Vec::new();
    while let Some(call) = part.take_call() {
        seen.push(call.event());
    }
    seen
}

#[test]
fn register_while_a_project_is_current_installs_once() {
    let mut part = RecordPart::new();
    assert_eq!(part.register(3, callback(), 5, true), 0);
    assert_eq!(events(&mut part), [PART_INSTALLED]);
    assert_eq!(events(&mut part), std::vec::Vec::<u32>::new());
}

#[test]
fn register_with_no_project_waits_for_the_first_install() {
    let mut part = RecordPart::new();
    assert_eq!(part.register(3, callback(), 0, false), 0);
    assert!(events(&mut part).is_empty());
    part.image_installed(1);
    assert_eq!(events(&mut part), [PART_INSTALLED]);
}

#[test]
fn an_install_is_told_once_however_often_it_is_seen() {
    let mut part = RecordPart::new();
    part.register(3, callback(), 2, false);
    part.image_installed(3);
    part.image_installed(3);
    assert_eq!(events(&mut part), [PART_INSTALLED]);
    part.image_installed(3);
    assert!(events(&mut part).is_empty());
    part.image_installed(4);
    assert_eq!(events(&mut part), [PART_INSTALLED]);
}

#[test]
fn a_save_waits_for_the_call_and_the_answer_is_used_once() {
    let mut part = RecordPart::new();
    part.register(3, callback(), 0, false);
    assert!(!part.may_freeze(1));
    assert!(!part.may_freeze(1), "asking again changes nothing");
    assert_eq!(events(&mut part), [PART_BEFORE_FREEZE]);
    assert!(part.may_freeze(1));
    assert!(!part.may_freeze(1), "the next save asks again");
}

#[test]
fn a_call_made_for_another_image_does_not_let_a_save_freeze() {
    let mut part = RecordPart::new();
    part.register(3, callback(), 0, false);
    assert!(!part.may_freeze(1));
    assert_eq!(events(&mut part), [PART_BEFORE_FREEZE]);
    assert!(!part.may_freeze(2));
    assert_eq!(events(&mut part), [PART_BEFORE_FREEZE]);
    assert!(part.may_freeze(2));
}

#[test]
fn with_no_part_a_save_freezes_and_nothing_is_due() {
    let mut part = RecordPart::new();
    part.image_installed(9);
    assert!(part.may_freeze(9));
    assert!(!part.is_due() && part.take_call().is_none());
}

#[test]
fn an_install_comes_before_a_freeze() {
    let mut part = RecordPart::new();
    part.register(3, callback(), 0, false);
    part.may_freeze(1);
    part.image_installed(1);
    assert_eq!(events(&mut part), [PART_INSTALLED, PART_BEFORE_FREEZE]);
}

#[test]
fn tags_of_the_file_are_refused_and_a_second_tag_is_busy() {
    let mut part = RecordPart::new();
    assert_eq!(part.register(2, callback(), 0, false), E_RANGE);
    assert_eq!(part.register(3, callback(), 0, false), 0);
    assert_eq!(part.register(4, callback(), 0, false), E_BUSY);
    assert_eq!(part.register(3, callback(), 0, false), 0);
    assert!(part.holds(3) && !part.holds(4));
}

#[test]
fn a_part_whose_module_is_gone_is_forgotten_by_its_first_failed_call() {
    let mut part = RecordPart::new();
    part.register(3, callback(), 0, true);
    let call = part.take_call().unwrap();
    assert!(!part.fired(&call, 0));
    assert!(part.holds(3));
    assert!(part.fired(&call, E_NOT_FOUND));
    assert!(!part.holds(3));
    assert!(!part.fired(&call, E_NOT_FOUND));
}

#[test]
fn a_failed_call_of_an_old_registration_does_not_drop_a_new_one() {
    let mut part = RecordPart::new();
    part.register(3, callback(), 0, true);
    let old = part.take_call().unwrap();
    part.register(3, callback_with(8 as *mut u8), 0, false);
    assert!(!part.fired(&old, E_NOT_FOUND));
    assert!(part.holds(3));
}

#[test]
fn registering_the_same_tag_again_keeps_a_due_freeze() {
    let mut part = RecordPart::new();
    part.register(3, callback(), 0, false);
    part.may_freeze(1);
    assert_eq!(part.register(3, callback_with(8 as *mut u8), 0, false), 0);
    assert!(part.is_due());
    assert_eq!(events(&mut part), [PART_BEFORE_FREEZE]);
}

#[test]
fn the_reserve_belongs_to_the_registered_part_and_goes_with_it() {
    let mut part = RecordPart::new();
    assert_eq!(part.room(), Room::whole());
    assert_eq!(part.reserve(3, 100), E_NOT_FOUND, "no part, no reserve");
    part.register(3, callback(), 0, true);
    assert_eq!(part.reserve(3, 100), 0);
    assert_eq!(part.room(), Room::keeping(100));
    assert_eq!(part.reserve(4, 40), E_NOT_FOUND, "another tag");
    // a new reserve replaces it (0 gives it back); registering again keeps it
    assert_eq!(part.reserve(3, 40), 0);
    assert_eq!(part.room(), Room::keeping(40));
    part.register(3, callback(), 0, false);
    assert_eq!(part.room(), Room::keeping(40));
    assert_eq!(part.reserve(3, 0), 0);
    assert_eq!(part.room(), Room::whole());
    // a part whose module is gone gives it back with the registration
    part.reserve(3, 100);
    part.register(3, callback(), 0, true);
    let call = part.take_call().unwrap();
    assert!(part.fired(&call, E_NOT_FOUND));
    assert_eq!(part.room(), Room::whole());
}

#[test]
fn a_changed_reserve_makes_nothing_due_and_keeps_what_is_due_and_a_new_registration_makes_the_install_due(
) {
    let mut part = RecordPart::new();
    part.register(3, callback(), 5, true);
    assert_eq!(events(&mut part), [PART_INSTALLED]);
    assert!(!part.is_due());
    // a reserve that changes (an effect is loaded or unloaded) is no reason to call the part
    assert_eq!(part.reserve(3, 200), 0);
    assert_eq!(part.reserve(3, 50), 0);
    assert!(!part.is_due() && part.take_call().is_none());
    // what is due stays due
    part.may_freeze(5);
    assert_eq!(part.reserve(3, 300), 0);
    assert!(part.is_due());
    assert_eq!(events(&mut part), [PART_BEFORE_FREEZE]);
    // a registration (a reloaded service) while a project is current makes the install due again
    part.register(3, callback(), 5, true);
    assert_eq!(events(&mut part), [PART_INSTALLED]);
    assert_eq!(part.room(), Room::keeping(300), "the reserve was kept");
}
