//! The FX ROUTING steps over `FakeCore` and a fake `Ui`: the list text, the routes offered, what a pick writes and queues, and the toasts.
use super::*;
use crate::effects::fixture::{effect as effect_of, empty, put};
use crate::effects::Effects;
use crate::image;
use crate::route_change::RouteChange;
use crate::route_view::RouteView;
use dkrt_sdk::{E_RELOAD_PLAYING, LIVE_RELOAD, OK};
use dkrt_test_support::FakeCore;
use std::string::{String, ToString};
use std::sync::MutexGuard;
use std::vec::Vec;

const DEVICE: u32 = 1;

/// The steps over one `RouteChange`, as the tests call them.
struct Routing(RouteChange);

impl Routing {
    fn new() -> Routing {
        Routing(RouteChange::new())
    }
    fn list<C: dkrt_abi::core_api::CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        ui: &mut FakeUi,
    ) {
        RouteMenu::list(&mut self.0, core, effects, ui)
    }
    fn pick_effect<C: dkrt_abi::core_api::CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        ui: &mut FakeUi,
        index: usize,
    ) {
        RouteMenu::pick_effect(&mut self.0, core, effects, ui, index)
    }
    fn pick_route<C: dkrt_abi::core_api::CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        ui: &mut FakeUi,
        index: usize,
    ) {
        RouteMenu::pick_route(&mut self.0, core, effects, &mut RouteView::new(), ui, index)
    }
    fn poll_job<C: dkrt_abi::core_api::CoreApi>(&mut self, core: &C, ui: &mut FakeUi) {
        RouteMenu::poll(&mut self.0, core, ui)
    }
    fn effect_gone<C: dkrt_abi::core_api::CoreApi>(&mut self, core: &C, owner: u8) {
        self.0.effect_gone(core, owner)
    }
}

/// The service's statics for one test: the table bound, the rows a test gives, and all of it cleared again when the test ends (also when it fails).
pub(crate) struct Arena {
    _lock: MutexGuard<'static, ()>,
    pub(crate) core: FakeCore,
    /// The rows a test gives (the owner of the rows is `Effects`).
    pub(crate) effects: core::cell::RefCell<Effects>,
}

impl Arena {
    /// `cells` send cells on the device.
    pub(crate) fn new(cells: u32) -> Arena {
        let lock = crate::test_lock::hold();
        let mut core = FakeCore::new();
        core.device = DEVICE;
        core.set_rows_blocks(&[(2, 40, 24, 0x75), (3, 90, 2, 0x75)]);
        core.place_param_blocks(dkrt_svc_rows::param_blocks);
        let facts = image::DeviceFacts {
            device: DEVICE,
            page_first: 14,
            slots: 3,
            values_n: 32,
            send_cells: cells,
            knob_block: 2,
            send_block: 3,
            track_page: 13,
            ..Default::default()
        };
        // SAFETY: the lock is held
        unsafe {
            assert_eq!(image::PageTable.bind_facts(&core, &facts), OK);
        }
        Arena {
            _lock: lock,
            core,
            effects: core::cell::RefCell::new(empty()),
        }
    }

    /// Effect row `k` of module `id` (record `k`, so owner `k + 1`) that allows `allow`, saved as `saved` (None: no entry; the default is master).
    pub(crate) fn effect(&self, k: usize, id: &str, allow: u8, saved: Option<u8>) {
        put(
            &mut self.effects.borrow_mut(),
            k,
            effect_of(k, id.as_bytes(), allow, MASTER, false),
        );
        let mut path = std::format!("modules/{id}.dkm").into_bytes();
        path.push(0);
        let mut loaded = self.core.loaded.borrow_mut();
        while loaded.len() <= k {
            loaded.push((std::vec![0], std::vec![0]));
        }
        loaded[k] = (id.bytes().chain([0]).collect(), path);
        if let Some(v) = saved {
            self.core
                .settings
                .borrow_mut()
                .push((std::format!("fx/route/{id}").into_bytes(), std::vec![v]));
        }
    }

    fn setting(&self, id: &str) -> Option<Vec<u8>> {
        let key = std::format!("fx/route/{id}").into_bytes();
        self.core
            .settings
            .borrow()
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        // SAFETY: the lock is still held
        unsafe {
            image::PageTable.unbind();
        }
    }
}

const MASTER: u8 = dkheader::page::DK_ROUTE_MASTER as u8;
const SEND: u8 = dkheader::page::DK_ROUTE_SEND as u8;
const BOTH: u8 = MASTER | SEND;

/// What the steps showed.
#[derive(Default)]
struct FakeUi {
    choices: Vec<(String, Vec<String>, Step)>,
    toasts: Vec<String>,
    /// A dialog is already open: `choice` shows nothing.
    busy: bool,
}

impl Ui for FakeUi {
    fn choice(&mut self, title: &Line, items: &[Line], step: Step) -> bool {
        if self.busy {
            return false;
        }
        self.choices.push((
            title.as_str().to_string(),
            items.iter().map(|l| l.as_str().to_string()).collect(),
            step,
        ));
        true
    }
    fn toast(&mut self, text: &Line) {
        self.toasts.push(text.as_str().to_string());
    }
}

fn items(ui: &FakeUi) -> Vec<&str> {
    ui.choices[0].1.iter().map(String::as_str).collect()
}

#[test]
fn the_list_has_a_row_for_each_effect_with_its_name_and_saved_route() {
    let a = Arena::new(2);
    a.effect(0, "em/freqshift", BOTH, Some(0));
    a.effect(2, "em/gain-send", BOTH, Some(1));
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    routing.list(&a.core, &a.effects.borrow(), &mut ui);
    assert_eq!(ui.choices.len(), 1);
    assert_eq!(ui.choices[0].0, "FX ROUTING");
    assert_eq!(ui.choices[0].2, Step::Effect);
    assert_eq!(items(&ui), ["FREQSHIFT\t: MASTER", "GAIN-SEND\t: SEND"]);
}

#[test]
fn a_name_that_fits_shows_whole_in_the_list_and_a_longer_one_is_cut_in_the_middle() {
    let a = Arena::new(2);
    a.effect(0, "x/nineteen-characters", BOTH, Some(0));
    a.effect(1, "x/abcdefghijklmnopqrstuvwxyz", BOTH, Some(1));
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    routing.list(&a.core, &a.effects.borrow(), &mut ui);
    // 19 characters stay; 26 become 19 with `..` in the middle
    assert_eq!(
        items(&ui),
        [
            "NINETEEN-CHARACTERS\t: MASTER",
            "ABCDEFGHI..STUVWXYZ\t: SEND"
        ]
    );
}

#[test]
fn names_that_differ_only_at_the_end_stay_apart_when_cut() {
    let (mut one, mut two) = (Line::new(), Line::new());
    one.put_fit(b"long-effect-name-one", 13);
    two.put_fit(b"long-effect-name-two", 13);
    assert_eq!(
        (one.as_str(), two.as_str()),
        ("LONG-E..E-ONE", "LONG-E..E-TWO")
    );
}

#[test]
fn the_title_and_the_toasts_keep_a_long_name_within_their_limits() {
    let a = Arena::new(1);
    a.effect(0, "x/a-very-long-effect-nam", BOTH, Some(1));
    a.effect(1, "x/a-very-long-sendonly-nam", SEND, None);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    routing.list(&a.core, &a.effects.borrow(), &mut ui);
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 0);
    assert_eq!(ui.choices[1].0, "A-VERY-L..ECT-NAM ROUTE");
    assert!(ui.choices[1].0.len() <= 23, "DK_UI_ROW");
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 1);
    assert_eq!(ui.toasts, ["A-VERY..Y-NAM: NO ROUTE FREE"]);
    assert!(ui.toasts[0].len() <= 31, "DK_UI_TOAST");
}

#[test]
fn a_pick_saves_nothing_when_the_row_changed_owner_since_the_effect_was_chosen() {
    let a = Arena::new(2);
    a.effect(0, "em/gain-send", BOTH, Some(MASTER));
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    routing.list(&a.core, &a.effects.borrow(), &mut ui);
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 0);
    // the module of the row was reloaded (or replaced) while the popup was open: the row has a new owner
    put(
        &mut a.effects.borrow_mut(),
        0,
        effect_of(6, b"em/gain-send", BOTH, MASTER, false),
    );
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, 1);
    assert_eq!(
        a.setting("em/gain-send"),
        Some(std::vec![MASTER]),
        "not saved"
    );
    assert_eq!(ui.toasts, ["BUSY: TRY AGAIN"]);
}

#[test]
fn a_list_or_effect_pick_says_busy_when_a_dialog_is_already_open() {
    let a = Arena::new(2);
    a.effect(0, "em/gain-send", BOTH, Some(MASTER));
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    ui.busy = true;
    routing.list(&a.core, &a.effects.borrow(), &mut ui);
    assert_eq!(ui.toasts, ["BUSY: TRY AGAIN"]);
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 0);
    assert_eq!(ui.toasts, ["BUSY: TRY AGAIN", "BUSY: TRY AGAIN"]);
}

#[test]
fn a_send_only_effect_with_no_cell_free_offers_nothing_and_says_so() {
    let a = Arena::new(1);
    a.effect(0, "em/gain-send", SEND, Some(1));
    a.effect(1, "em/send-only", SEND, Some(0));
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    routing.list(&a.core, &a.effects.borrow(), &mut ui);
    // the second effect is the second row of the list: its only route is taken by the first
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 1);
    assert_eq!(ui.choices.len(), 1, "no route popup, only the list");
    assert_eq!(ui.toasts.len(), 1);
    assert!(
        ui.toasts[0].contains("SEND-ONLY") && ui.toasts[0].ends_with("NO ROUTE FREE"),
        "{:?}",
        ui.toasts
    );
    assert_eq!(
        a.setting("em/send-only"),
        Some(std::vec![0]),
        "nothing is saved"
    );
}

#[test]
fn a_send_only_effect_with_a_cell_free_offers_the_send_route_alone() {
    let a = Arena::new(2);
    a.effect(0, "em/gain-send", SEND, Some(1));
    a.effect(1, "em/send-only", SEND, Some(0));
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    routing.list(&a.core, &a.effects.borrow(), &mut ui);
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 1);
    assert_eq!(ui.choices.len(), 2);
    assert_eq!(ui.choices[1].2, Step::Route);
    assert_eq!(ui.choices[1].1, ["SEND"]);
}

/// An effect "em/gain-send" on row 0 that allows both routes, saved as send, listed and chosen: the route popup offers SEND first, then MASTER.
fn chosen(a: &Arena, routing: &mut Routing, ui: &mut FakeUi) {
    a.effect(0, "em/gain-send", BOTH, Some(SAVED_SEND));
    routing.list(&a.core, &a.effects.borrow(), ui);
    routing.pick_effect(&a.core, &a.effects.borrow(), ui, 0);
    assert_eq!(ui.choices[1].1, ["SEND", "MASTER"]);
}

/// The route bytes of the setting `fx/route/<id>`.
const SAVED_MASTER: u8 = 0;
const SAVED_SEND: u8 = 1;
const MASTER_ITEM: usize = 1;
const SEND_ITEM: usize = 0;

/// The end of the reload job the pick queued, as the live state reports it.
fn job_ends(a: &Arena, result: i32) {
    a.core.live_job.set([2, result as u32, 1, 0, LIVE_RELOAD]);
}

#[test]
fn a_changed_route_is_saved_first_and_then_the_reload_of_its_module_is_queued() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    assert_eq!(a.setting("em/gain-send"), Some(std::vec![SAVED_MASTER]));
    assert_eq!(
        *a.core.live_calls.borrow(),
        [(LIVE_RELOAD, b"modules/em/gain-send.dkm".to_vec())]
    );
    assert!(
        ui.toasts.is_empty(),
        "the toast waits for the end of the job"
    );
}

#[test]
fn the_toast_of_a_pick_comes_once_when_its_reload_has_ended() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    routing.poll_job(&a.core, &mut ui);
    assert!(ui.toasts.is_empty(), "the job still runs");
    job_ends(&a, OK);
    routing.poll_job(&a.core, &mut ui);
    routing.poll_job(&a.core, &mut ui);
    assert_eq!(ui.toasts, ["GAIN-SEND: MASTER"]);
}

#[test]
fn a_reload_the_playing_transport_refused_is_asked_again_for_the_stop() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    job_ends(&a, E_RELOAD_PLAYING);
    routing.poll_job(&a.core, &mut ui);
    routing.poll_job(&a.core, &mut ui);
    assert_eq!(ui.toasts, ["GAIN-SEND: MASTER ON STOP"]);
    assert_eq!(
        *a.core.reload_when_possible.borrow(),
        [b"em/gain-send".to_vec()]
    );
}

#[test]
fn a_reload_that_failed_for_another_reason_says_restart_and_keeps_the_saved_route() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    job_ends(&a, -1);
    routing.poll_job(&a.core, &mut ui);
    assert_eq!(ui.toasts, ["GAIN-SEND: RESTART TO APPLY"]);
    assert_eq!(a.setting("em/gain-send"), Some(std::vec![SAVED_MASTER]));
}

#[test]
fn a_busy_loader_refuses_the_pick_and_nothing_is_saved() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    a.core.live_job.set([1, 0, 1, 0, LIVE_RELOAD]);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    assert_eq!(a.setting("em/gain-send"), Some(std::vec![SAVED_SEND]));
    assert!(a.core.live_calls.borrow().is_empty());
    assert_eq!(ui.toasts, ["BUSY: TRY AGAIN"]);
    // nothing waits: a later job end says nothing
    job_ends(&a, OK);
    routing.poll_job(&a.core, &mut ui);
    assert_eq!(ui.toasts.len(), 1);
}

#[test]
fn a_reload_the_runtime_cannot_queue_says_restart_and_keeps_the_saved_route() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    a.core.live_result.set(-1);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    assert_eq!(ui.toasts, ["GAIN-SEND: RESTART TO APPLY"]);
    assert_eq!(a.setting("em/gain-send"), Some(std::vec![SAVED_MASTER]));
}

#[test]
fn the_route_that_is_saved_already_is_shown_and_queues_no_reload() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    // the effect runs on the route that is saved
    let mut on_send = effect_of(0, b"em/gain-send", BOTH, MASTER, false);
    on_send.on_send();
    put(&mut a.effects.borrow_mut(), 0, on_send);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, SEND_ITEM);
    assert_eq!(ui.toasts, ["GAIN-SEND: SEND"]);
    assert!(a.core.live_calls.borrow().is_empty());
}

#[test]
fn the_route_picked_again_while_its_reload_waits_says_pending() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 0);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    assert_eq!(ui.toasts, ["GAIN-SEND: MASTER PENDING"]);
    assert_eq!(a.core.live_calls.borrow().len(), 1, "no second job");
}

#[test]
fn a_pick_while_the_reload_waits_for_the_stop_saves_it_and_asks_the_runtime_again() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    job_ends(&a, E_RELOAD_PLAYING);
    routing.poll_job(&a.core, &mut ui);
    routing.pick_effect(&a.core, &a.effects.borrow(), &mut ui, 0);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, SEND_ITEM);
    assert_eq!(
        ui.toasts.last().map(String::as_str),
        Some("GAIN-SEND: SEND ON STOP")
    );
    assert_eq!(a.setting("em/gain-send"), Some(std::vec![SAVED_SEND]));
    assert_eq!(a.core.reload_when_possible.borrow().len(), 2);
    assert_eq!(a.core.live_calls.borrow().len(), 1, "no second job");
}

#[test]
fn the_teardown_by_the_job_the_pick_queued_does_not_end_the_wait() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    // the job runs (phase 1) and takes the effect down
    routing.effect_gone(&a.core, 1);
    job_ends(&a, OK);
    routing.poll_job(&a.core, &mut ui);
    assert_eq!(ui.toasts, ["GAIN-SEND: MASTER"]);
}

#[test]
fn an_effect_that_goes_away_some_other_way_while_its_reload_waits_ends_the_wait() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    // no job runs now: another unload or reload took the effect down
    a.core.live_job.set([0, 0, 0, 0, 0]);
    routing.effect_gone(&a.core, 1);
    job_ends(&a, OK);
    routing.poll_job(&a.core, &mut ui);
    assert!(ui.toasts.is_empty());
}

#[test]
fn the_teardown_of_another_effect_leaves_the_wait_alone() {
    let a = Arena::new(2);
    let (mut routing, mut ui) = (Routing::new(), FakeUi::default());
    chosen(&a, &mut routing, &mut ui);
    routing.pick_route(&a.core, &a.effects.borrow(), &mut ui, MASTER_ITEM);
    a.core.live_job.set([0, 0, 0, 0, 0]);
    routing.effect_gone(&a.core, 2);
    job_ends(&a, OK);
    routing.poll_job(&a.core, &mut ui);
    assert_eq!(ui.toasts, ["GAIN-SEND: MASTER"]);
}
