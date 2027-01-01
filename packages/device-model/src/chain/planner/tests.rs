use super::*;
use super::super::bus::{Bus, Format, Layout};
use super::super::reach::Reach;
use super::super::site::{Context, Site};
use super::super::slots::Slots;
use super::super::stage::{Cpu, Stage};

const BUSES: [Bus<'static>; 2] = [
    Bus::new("lanes", Format::Q31, Layout::Lanes, 1),
    Bus::new("mix", Format::Q31, Layout::Interleaved, 2),
];
const STAGES: [Stage<'static>; 2] = [
    Stage::new("amp", Cpu::Peer, None, Some("lanes")),
    Stage::new("mixer", Cpu::Main, Some("lanes"), Some("mix")),
];

fn site(
    id: &'static str,
    stage: &'static str,
    serves: Route,
    bus: &'static str,
    budget: Option<u32>,
) -> Site<'static> {
    Site::new(id, stage, "anchor", serves, Context::Isr, bus, budget)
}

const MASTER: fn() -> Site<'static> = || site("master", "mixer", Route::Master, "mix", None);
const SEND: fn() -> Site<'static> = || site("send", "mixer", Route::Send, "mix", None);
const TRACK: fn() -> Site<'static> = || site("track", "amp", Route::Track, "lanes", None);

fn chain(sites: &[Site<'static>], total: u8, send: u8) -> Chain<'static> {
    Chain::build(32, &BUSES, &STAGES, sites, Slots::new(total, send)).unwrap()
}

const BOTH: u8 = 0b11;

#[test]
fn track_without_a_track_site_is_no_site() {
    let c = chain(&[MASTER(), SEND()], 3, 2);
    let w = Wish::new(1, Route::Track.bit(), Route::Track);
    assert_eq!(Planner::place(&c, &w, &Used::new()), Err(Refusal::NoSite));
}

#[test]
fn no_allowed_route_is_refused() {
    let c = chain(&[MASTER()], 3, 0);
    assert_eq!(
        Planner::place(&c, &Wish::new(1, 0, Route::Master), &Used::new()),
        Err(Refusal::RouteNotAllowed)
    );
    assert_eq!(
        Planner::place(&c, &Wish::new(1, 0b1000, Route::Master), &Used::new()),
        Err(Refusal::RouteNotAllowed)
    );
}

#[test]
fn a_default_send_without_a_send_site_falls_back_to_master() {
    let c = chain(&[MASTER()], 3, 0);
    let p = Planner::place(&c, &Wish::new(1, BOTH, Route::Send), &Used::new()).unwrap();
    assert_eq!(p.route(), Route::Master);
}

#[test]
fn the_default_is_honoured_when_the_chain_serves_it() {
    let c = chain(&[MASTER(), SEND()], 3, 2);
    let p = Planner::place(&c, &Wish::new(1, BOTH, Route::Send), &Used::new()).unwrap();
    assert_eq!((p.route(), c.sites()[p.site()].id()), (Route::Send, "send"));
}

#[test]
fn a_saved_route_wins_and_a_disallowed_one_gives_the_default() {
    let c = chain(&[MASTER(), SEND()], 3, 2);
    let saved = Wish::new(1, BOTH, Route::Send).with_saved(Some(Route::Master));
    assert_eq!(
        Planner::place(&c, &saved, &Used::new()).unwrap().route(),
        Route::Master
    );
    let disallowed = Wish::new(1, Route::Send.bit(), Route::Send).with_saved(Some(Route::Master));
    assert_eq!(
        Planner::place(&c, &disallowed, &Used::new())
            .unwrap()
            .route(),
        Route::Send
    );
}

#[test]
fn swapping_master_to_track_changes_only_route_and_site() {
    let c = chain(&[MASTER(), TRACK()], 2, 0);
    let w = Wish::new(7, Route::Master.bit() | Route::Track.bit(), Route::Master).with_cost(5);
    let a = Planner::place(&c, &w, &Used::new()).unwrap();
    let b = Planner::swap(&c, &a, Route::Track).unwrap();
    assert_eq!(b.route(), Route::Track);
    assert_eq!(c.sites()[b.site()].id(), "track");
    assert_eq!(
        (b.effect(), b.row(), b.cost()),
        (a.effect(), a.row(), a.cost())
    );
    assert_eq!(Planner::swap(&c, &a, Route::Send), Err(Refusal::NoSite));
}

#[test]
fn rows_run_out_per_pool_and_per_route() {
    let c = chain(&[MASTER(), SEND()], 3, 1);
    let mut used = Used::new();
    let send = Wish::new(1, Route::Send.bit(), Route::Send);
    let first = Planner::place(&c, &send, &used).unwrap();
    assert_eq!(first.row(), 0);
    used.add(&first);
    assert_eq!(
        Planner::place(&c, &send, &used),
        Err(Refusal::NoSlot),
        "one send row"
    );
    let master = Wish::new(2, Route::Master.bit(), Route::Master);
    for row in 1..3 {
        let p = Planner::place(&c, &master, &used).unwrap();
        assert_eq!(p.row(), row);
        used.add(&p);
    }
    assert_eq!(
        Planner::place(&c, &master, &used),
        Err(Refusal::NoSlot),
        "pool of three"
    );
    used.remove(&first);
    assert_eq!(
        Planner::place(&c, &master, &used).unwrap().row(),
        0,
        "a freed row is reused"
    );
}

#[test]
fn a_route_with_a_site_but_no_rows_is_no_slot() {
    let c = chain(&[SEND()], 3, 0);
    assert_eq!(
        Planner::place(
            &c,
            &Wish::new(1, Route::Send.bit(), Route::Send),
            &Used::new()
        ),
        Err(Refusal::NoSlot)
    );
}

#[test]
fn a_site_budget_bounds_the_cost() {
    let c = chain(
        &[site("master", "mixer", Route::Master, "mix", Some(10))],
        3,
        0,
    );
    let mut used = Used::new();
    let w = Wish::new(1, Route::Master.bit(), Route::Master).with_cost(6);
    let p = Planner::place(&c, &w, &used).unwrap();
    used.add(&p);
    assert_eq!(Planner::place(&c, &w, &used), Err(Refusal::Budget));
}

#[test]
fn the_route_is_asked_of_a_reach_and_what_is_taken() {
    let reach = Reach::new(BOTH, Slots::new(3, 1));
    let both = Wish::new(1, BOTH, Route::Master);
    let none = Used::new();
    let one_send = Used::counted(0b1, [0, 1, 0]);
    assert_eq!(Planner::route(&reach, &both, &none), Ok(Route::Master));
    let send = both.with_saved(Some(Route::Send));
    assert_eq!(Planner::route(&reach, &send, &none), Ok(Route::Send));
    assert_eq!(
        Planner::route(&reach, &send, &one_send),
        Err(Refusal::NoSlot),
        "a full route is a refusal, not another route"
    );
    let only_send = Wish::new(1, Route::Send.bit(), Route::Send);
    let no_send = Reach::new(Route::Master.bit(), Slots::new(3, 0));
    assert_eq!(
        Planner::route(&no_send, &only_send, &none),
        Err(Refusal::NoSite)
    );
}

#[test]
fn a_served_route_with_no_rows_is_full_never_another_route() {
    let reach = Reach::new(BOTH, Slots::new(3, 0));
    let saved = Wish::new(1, BOTH, Route::Master).with_saved(Some(Route::Send));
    assert_eq!(
        Planner::route(&reach, &saved, &Used::new()),
        Err(Refusal::NoSlot)
    );
    let only_send = Wish::new(1, Route::Send.bit(), Route::Send);
    assert_eq!(
        Planner::route(&reach, &only_send, &Used::new()),
        Err(Refusal::NoSlot)
    );
    let master = Wish::new(1, BOTH, Route::Master);
    assert_eq!(
        Planner::route(&reach, &master, &Used::new()),
        Ok(Route::Master)
    );
}
