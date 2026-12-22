//! `ModuleCallback` (`dkrt-abi`) over `FakeCore`: the owner comes from the running module, and a call runs as that owner.
use core::cell::Cell;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::{E_NOT_FOUND, OK};
use dkrt_test_support::FakeCore;
use std::cell::RefCell;

thread_local! {
    /// What the callbacks saw: the source that ran them and their index.
    static SEEN: RefCell<Vec<(u8, u32)>> = const { RefCell::new(Vec::new()) };
}

/// The argument is the core's source cell, so the callback can say which module it runs as.
unsafe extern "C" fn record(arg: *mut u8, index: u32) {
    let source = (*(arg as *const Cell<u8>)).get();
    SEEN.with(|s| s.borrow_mut().push((source, index)));
}

fn loaded(owner: u8) -> FakeCore {
    let core = FakeCore::new();
    core.load_module(owner, b"test/module");
    core
}

fn arg(core: &FakeCore) -> *mut u8 {
    &core.source as *const Cell<u8> as *mut u8
}

fn seen() -> Vec<(u8, u32)> {
    SEEN.with(|s| s.borrow_mut().drain(..).collect())
}

#[test]
fn capture_refuses_outside_module_code() {
    let core = FakeCore::new();
    core.source.set(0);
    assert!(unsafe { ModuleCallback::capture(&core, record, arg(&core)) }.is_none());
}

#[test]
fn capture_takes_the_running_module_as_the_owner() {
    let core = loaded(3);
    core.source.set(3);
    let cb = unsafe { ModuleCallback::capture(&core, record, arg(&core)) }.expect("a module runs");
    assert_eq!(cb.owner(), 3);
}

#[test]
fn a_call_runs_as_its_owner_and_the_caller_is_the_source_again_after() {
    let core = loaded(3);
    core.source.set(3);
    let cb = unsafe { ModuleCallback::capture(&core, record, arg(&core)) }.unwrap();
    core.source.set(0);
    seen();
    assert_eq!(cb.call(&core, 4), OK);
    assert_eq!(
        seen(),
        [(3, 4)],
        "inside the callback the owner is the source"
    );
    assert_eq!(core.current_source(), 0);
}

#[test]
fn no_callback_has_owner_zero() {
    let core = FakeCore::new();
    // SAFETY: `record` only reads its argument.
    assert!(unsafe { ModuleCallback::of(&core, 0, record, arg(&core)) }.is_none());
    seen();
    // SAFETY: as above.
    assert_eq!(
        unsafe { core.call_module(0, 0, DevAddr::of_code(record as *const ()), arg(&core), 1) },
        E_NOT_FOUND
    );
    assert!(seen().is_empty(), "a refused call runs nothing");
}

#[test]
fn a_call_is_refused_once_its_module_is_unloaded_or_its_record_took_another_file() {
    let core = loaded(3);
    core.source.set(3);
    let cb = unsafe { ModuleCallback::capture(&core, record, arg(&core)) }.unwrap();
    core.source.set(0);
    seen();
    core.unload_module(3);
    assert_eq!(cb.call(&core, 1), E_NOT_FOUND);
    core.load_module(3, b"test/other");
    assert_eq!(
        cb.call(&core, 1),
        E_NOT_FOUND,
        "the slot holds another file now"
    );
    assert!(seen().is_empty(), "a refused call runs nothing");
}
