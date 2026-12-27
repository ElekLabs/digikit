//! What a pick saves, and where: the route's key and byte in the open project, else on the device. And the moves a project's install asks for, over a fake of the live job.
use super::*;
use crate::effects::fixture::{effect, loaded, put as put_row, ROUTE_MASTER, ROUTE_SEND};
use crate::route_choice::choice;
use crate::route_menu::tests::Arena;
use crate::route_menu::HOST_TOASTS;
use core::sync::atomic::Ordering;
use dkrt_sdk::proto::E_STATE;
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
fn with_no_project_a_changed_route_is_saved_on_the_device_once_as_one_byte() {
    assert_eq!(pick(None, Route::Send, OK), [put(1)]);
    assert_eq!(pick(Some(1), Route::Master, OK), [put(0)]);
    assert_eq!(pick(Some(1), Route::Send, OK), []);
}

/// One effect of module `test/a` in row 1 that runs on the master, over a core with a project open or none, and the change that moves it.
fn one() -> (FakeCore, Effects, RouteChange) {
    let core = FakeCore::new();
    core.load_module(1, b"test/a");
    let both = ROUTE_MASTER | ROUTE_SEND;
    let effects = loaded(&[(1, effect(0, b"test/a", both, ROUTE_MASTER, false))]);
    let mut change = RouteChange::new();
    change.row = 1;
    (core, effects, change)
}

fn request(core: &FakeCore, effects: &Effects, change: &mut RouteChange, route: Route) -> Request {
    // SAFETY: the lock of the test is held
    let c = unsafe { choice(core, effects, change.row) }.unwrap();
    change.request(core, effects, &mut RouteView::new(), &c, route)
}

fn project_value(core: &FakeCore) -> Option<Vec<u8>> {
    let project = core.project.borrow();
    let entries = project.as_ref()?;
    entries
        .iter()
        .find(|(k, _)| k == b"~fx/route/test/a")
        .map(|(_, v)| v.clone())
}

#[test]
fn a_pick_is_saved_in_the_open_project_and_not_on_the_device() {
    let _g = crate::test_lock::hold();
    let (core, effects, mut change) = one();
    *core.project.borrow_mut() = Some(Vec::new());
    assert_eq!(
        request(&core, &effects, &mut change, Route::Send),
        Request::Queued
    );
    assert_eq!(project_value(&core), Some(std::vec![1]));
    assert_eq!(puts(&core), [], "the device value is as it was");
}

#[test]
fn a_running_job_refuses_the_pick_and_nothing_is_saved() {
    let _g = crate::test_lock::hold();
    let (core, effects, mut change) = one();
    *core.project.borrow_mut() = Some(Vec::new());
    core.live_job.set([1, 0, 1, 0, LIVE_RELOAD]);
    assert_eq!(
        request(&core, &effects, &mut change, Route::Send),
        Request::Busy
    );
    assert_eq!(project_value(&core), None);
    assert_eq!(puts(&core), []);
    assert!(core.live_calls.borrow().is_empty());
}

/// A send page of one cell, the effect of `test/a` on the master in row 0, a project that says SEND for it, and the change after the install.
fn installed() -> (Arena, RouteChange) {
    installed_with(1)
}

fn installed_with(cells: u32) -> (Arena, RouteChange) {
    let arena = Arena::new(cells);
    arena.effect(0, "test/a", ROUTE_MASTER | ROUTE_SEND, None);
    *arena.core.project.borrow_mut() =
        Some(std::vec![(b"~fx/route/test/a".to_vec(), std::vec![1])]);
    let mut change = RouteChange::new();
    change.installed();
    (arena, change)
}

/// `test/a` and `test/b` on the master, both wanted on the send page of `cells` cells.
fn installed_two(cells: u32) -> (Arena, RouteChange) {
    let (arena, change) = installed_with(cells);
    arena.effect(1, "test/b", ROUTE_MASTER | ROUTE_SEND, None);
    if let Some(project) = arena.core.project.borrow_mut().as_mut() {
        project.push((b"~fx/route/test/b".to_vec(), std::vec![1]));
    }
    (arena, change)
}

fn end_job(core: &FakeCore, result: i32) {
    core.live_job.set([2, result as u32, 0, 0, LIVE_RELOAD]);
}

#[test]
fn an_install_queues_one_reload_when_no_job_runs() {
    let (arena, mut change) = installed();
    let (core, effects) = (&arena.core, &*arena.effects.borrow());
    core.live_job.set([1, 0, 1, 0, LIVE_RELOAD]);
    change.advance(core, effects);
    assert!(core.live_calls.borrow().is_empty(), "another job runs");
    end_job(core, OK);
    change.advance(core, effects);
    change.advance(core, effects);
    assert_eq!(core.live_calls.borrow().len(), 1);
    end_job(core, OK);
    assert_eq!(
        change.poll(core).map(|f| f.done),
        Some(Done::Applied(Route::Send))
    );
    change.advance(core, effects);
    assert_eq!(
        core.live_calls.borrow().len(),
        1,
        "an effect moves once for an install, so a load that did not take is not repeated"
    );
    assert!(puts(core).is_empty(), "a move writes no setting");
}

#[test]
fn a_move_while_the_transport_plays_waits_for_the_stop_and_another_project_decides_anew() {
    let (arena, mut change) = installed();
    let (core, effects) = (&arena.core, &*arena.effects.borrow());
    change.advance(core, effects);
    end_job(core, E_RELOAD_PLAYING);
    assert_eq!(
        change.poll(core).map(|f| f.done),
        Some(Done::OnStop(Route::Send))
    );
    change.advance(core, effects);
    assert_eq!(core.live_calls.borrow().len(), 1, "it waits for the stop");
    assert_eq!(
        core.reload_when_possible.borrow().as_slice(),
        [b"test/a".to_vec()]
    );
    // a project without a route of its own: the effect is where it is wanted
    *core.project.borrow_mut() = Some(Vec::new());
    change.installed();
    change.advance(core, effects);
    assert_eq!(core.live_calls.borrow().len(), 1);
    // and back: it is moved again
    *core.project.borrow_mut() = Some(std::vec![(b"~fx/route/test/a".to_vec(), std::vec![1])]);
    change.installed();
    change.advance(core, effects);
    assert_eq!(core.live_calls.borrow().len(), 2);
}

#[test]
fn a_load_that_finds_no_free_cell_is_told_as_no_route() {
    let (arena, mut change) = installed();
    let (core, effects) = (&arena.core, &*arena.effects.borrow());
    change.advance(core, effects);
    end_job(core, E_PLAN_FIT);
    assert_eq!(change.poll(core).map(|f| f.done), Some(Done::NoRoute));
}

/// The project wants SEND, the effect still runs on the master after a move that failed: the pick of SEND is pending, not applied, and moves it again.
#[test]
fn a_pick_of_the_wanted_route_an_effect_is_not_on_moves_it_again() {
    let (arena, mut change) = installed();
    let (core, effects) = (&arena.core, &*arena.effects.borrow());
    change.advance(core, effects);
    end_job(core, E_STATE);
    change.poll(core);
    change.advance(core, effects);
    assert_eq!(
        request(core, effects, &mut change, Route::Send),
        Request::Says {
            route: Route::Send,
            tail: Tail::Pending
        }
    );
    change.advance(core, effects);
    assert_eq!(core.live_calls.borrow().len(), 2);
}

/// The runtime drops a deferred reload after three refusals (a menu of the module is open) and no detach follows: the next effect moves all the same.
#[test]
fn a_move_that_waits_for_the_stop_does_not_hold_back_the_next_effect() {
    let (arena, mut change) = installed_two(2);
    let (core, effects) = (&arena.core, &*arena.effects.borrow());
    change.advance(core, effects);
    end_job(core, E_RELOAD_PLAYING);
    change.poll(core);
    change.advance(core, effects);
    assert_eq!(core.live_calls.borrow().len(), 2);
}

/// `test/a` leaves the only cell for the master and `test/b` wants it, while the transport plays: `test/b` waits, and moves once the reload of `test/a` at the stop has run.
#[test]
fn an_effect_waits_for_the_cell_of_a_move_that_waits_for_the_stop() {
    let (arena, mut change) = installed_two(1);
    let on_master = effect(0, b"test/a", ROUTE_MASTER | ROUTE_SEND, ROUTE_MASTER, false);
    let on_send = effect(0, b"test/a", ROUTE_MASTER | ROUTE_SEND, ROUTE_MASTER, true);
    put_row(&mut arena.effects.borrow_mut(), 0, on_send);
    arena.core.project.borrow_mut().as_mut().unwrap()[0].1 = std::vec![0];
    let core = &arena.core;
    change.advance(core, &arena.effects.borrow());
    end_job(core, E_RELOAD_PLAYING);
    change.poll(core);
    change.advance(core, &arena.effects.borrow());
    assert_eq!(
        core.live_calls.borrow().len(),
        1,
        "no cell for `test/b` yet"
    );
    // the runtime reloads `test/a` at the stop
    change.effect_gone(core, 1);
    put_row(&mut arena.effects.borrow_mut(), 0, on_master);
    change.advance(core, &arena.effects.borrow());
    assert_eq!(core.live_calls.borrow().len(), 2);
}

/// A move the runtime does not even queue is told, so a re-pick does not answer "pending" and nothing more.
#[test]
fn a_move_the_runtime_refuses_to_queue_is_told() {
    let (arena, mut change) = installed();
    let (core, effects) = (&arena.core, &*arena.effects.borrow());
    core.live_result.set(E_STATE);
    let before = HOST_TOASTS.load(Ordering::Relaxed);
    crate::route_menu::poll(&mut change, core, effects, 0);
    assert_eq!(HOST_TOASTS.load(Ordering::Relaxed), before + 1);
    assert_eq!(
        request(core, effects, &mut change, Route::Send),
        Request::Says {
            route: Route::Send,
            tail: Tail::Pending
        }
    );
    crate::route_menu::poll(&mut change, core, effects, 0);
    assert_eq!(HOST_TOASTS.load(Ordering::Relaxed), before + 2);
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
