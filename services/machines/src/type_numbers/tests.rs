//! Each verb of `TypeNumbers` on a fresh object; the plan's rules over stored maps are in `tests/assign.rs`.
use super::*;
use dkrt_test_support::{FakeCore, SettleBacking};

const KEY: u32 = 0x00aa_00;

fn numbers() -> TypeNumbers {
    TypeNumbers::new(std::boxed::Box::leak(std::boxed::Box::new(State::new())))
}

fn core() -> FakeCore {
    let mut core = FakeCore::new();
    core.device = dkrt_abi::profiles::DT2.id;
    core.boot_index.set(0);
    core
}

/// The plan of a boot with one module that has the machine `KEY`.
fn plan(n: &mut TypeNumbers, core: &FakeCore) {
    let mut backing = SettleBacking::new();
    let mut selection = backing.ctx();
    selection.count = 1;
    selection.add_key(0, SERVICE_MACHINE, KIND_MACHINE, KEY);
    // SAFETY: the selection is the test's own
    unsafe { n.plan(core, &selection) };
}

#[test]
fn fresh_numbers_hold_nothing() {
    let n = numbers();
    assert_eq!(n.map_used(), 0);
    assert!(!n.holds(16));
    assert_eq!((n.hash_of(16), n.number_at(0)), (0, 0));
    assert_eq!(n.resolve(&core(), KEY), 0);
}

#[test]
fn a_planned_machine_has_a_number_the_map_holds() {
    let (mut n, core) = (numbers(), core());
    plan(&mut n, &core);
    let t = n.resolve(&core, KEY);
    assert_eq!(t, dkrt_abi::profiles::DT2.dyn_type_first);
    assert!(n.holds(t));
    assert_eq!(
        (n.map_used(), n.hash_of(t), n.number_at(0)),
        (1, KEY >> 8, t)
    );
}

#[test]
fn a_carried_map_numbers_the_next_plan_only() {
    let (mut n, core) = (numbers(), core());
    let mut map = [0u32; MAP_N];
    map[0] = KEY | 19;
    n.carry(map);
    plan(&mut n, &core);
    assert_eq!(n.resolve(&core, KEY), 19);
    // the key is gone again: the plan after it reads the settings, not the carry
    core.settings.borrow_mut().clear();
    plan(&mut n, &core);
    assert_eq!(n.resolve(&core, KEY), 16);
}
