//! What a pick saves, and when: the route's key and byte on the device, in the order of the writes.
use super::*;
use crate::effects::fixture::{effect, loaded, ROUTE_MASTER, ROUTE_SEND};
use crate::route_choice::choice;
use dkrt_test_support::{FakeCore, ServiceCall};
use std::vec::Vec;

fn puts(core: &FakeCore) -> Vec<(Vec<u8>, Vec<u8>)> {
    core.calls()
        .iter()
        .filter_map(|c| match c {
            ServiceCall::SettingsPut(k, v) => Some((k.clone(), v.clone())),
            _ => None,
        })
        .collect()
}

fn put(value: u8) -> (Vec<u8>, Vec<u8>) {
    put_of("test/a", value)
}

fn put_of(id: &str, value: u8) -> (Vec<u8>, Vec<u8>) {
    (std::format!("fx/route/{id}").into_bytes(), std::vec![value])
}

/// The pick of `route` for row 1, which is saved as `saved` (the default, master, when `None`), with what the runtime answers to the reload.
fn pick(saved: Option<u8>, route: Route, live: i32) -> Vec<(Vec<u8>, Vec<u8>)> {
    pick_of("test/a", saved, route, live)
}

/// As `pick`, for the effect of the module `id`.
fn pick_of(id: &str, saved: Option<u8>, route: Route, live: i32) -> Vec<(Vec<u8>, Vec<u8>)> {
    let _g = crate::test_lock::hold();
    let core = FakeCore::new();
    core.live_result.set(live);
    // `module_path` of the effect's record
    core.loaded.borrow_mut().extend([
        (std::vec![0], std::vec![0]),
        (
            std::format!("{id}\0").into_bytes(),
            b"modules/a.dkm\0".to_vec(),
        ),
    ]);
    if let Some(v) = saved {
        core.settings
            .borrow_mut()
            .push((put_of(id, v).0, std::vec![v]));
    }
    let both = ROUTE_MASTER | ROUTE_SEND;
    let effects = loaded(&[(1, effect(1, id.as_bytes(), both, ROUTE_MASTER, false))]);
    let mut view = RouteView::new();
    let mut change = RouteChange::new();
    change.row = 1;
    // SAFETY: the lock is held
    let c = unsafe { choice(&core, &effects, 1) }.unwrap();
    change.request(&core, &effects, &mut view, &c, route);
    puts(&core)
}

#[test]
fn a_changed_route_is_saved_once_as_one_byte_and_the_saved_one_is_not_written_again() {
    assert_eq!(pick(None, Route::Send, OK), [put(1)]);
    assert_eq!(pick(Some(1), Route::Master, OK), [put(0)]);
    assert_eq!(pick(Some(1), Route::Send, OK), []);
}

#[test]
fn a_busy_reload_writes_the_old_route_back() {
    assert_eq!(pick(None, Route::Send, E_BUSY), [put(1), put(0)]);
}

/// A module name may hold `..` (`dkheader::valid_module_name`): the rule that refuses it in a module's own keys is not the FX routing's.
#[test]
fn an_effect_whose_id_holds_two_dots_saves_and_reads_its_route() {
    assert_eq!(
        pick_of("em/lo..fi", None, Route::Send, OK),
        [put_of("em/lo..fi", 1)]
    );
    assert_eq!(pick_of("em/lo..fi", Some(1), Route::Send, OK), []);
}
