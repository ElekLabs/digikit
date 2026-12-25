//! `ViewPages` over views in a fake core's memory.
use super::*;
use crate::route::Route;
use dkrt_abi::mem::FwMem;
use dkrt_test_support::FakeCore;
use std::boxed::Box;
use std::vec::Vec;

const MAIN: u32 = 0x1000;
const SCREEN: u32 = 0x2000;
const VPTR: u32 = 0x3000;
const HEAP: u32 = 0x9000;
/// The stock pages of the three views, and the view and buffer of each.
const STOCK: [&[u32]; 3] = [&[12], &[13, 14, 15], &[16, 17, 18, 19, 20]];
const OFFSETS: [u32; 3] = [0x124, 0x13c, 0x144];
const MASTER: usize = 2;
const BEGIN: u32 = 0x7c;
const END: u32 = 0x80;
const CAP: u32 = 0x84;
const INDEX: u32 = 0x90;

fn view(i: usize) -> u32 {
    0x4000 + 0x100 * i as u32
}

fn stock_buffer(i: usize) -> u32 {
    0x8000 + 0x100 * i as u32
}

fn core() -> FakeCore {
    let core = FakeCore::new();
    unsafe {
        core.wr(MAIN, SCREEN);
        for i in 0..3 {
            core.wr(SCREEN + OFFSETS[i], view(i));
            core.wr(view(i), VPTR);
            let end = stock_buffer(i) + 4 * STOCK[i].len() as u32;
            core.wr(view(i) + BEGIN, stock_buffer(i));
            core.wr(view(i) + END, end);
            core.wr(view(i) + CAP, end);
            core.wr(view(i) + INDEX, 0);
            for (n, &page) in STOCK[i].iter().enumerate() {
                core.wr(stock_buffer(i) + 4 * n as u32, page);
            }
        }
    }
    core
}

fn views() -> ViewPages {
    ViewPages::new(ViewFacts {
        main: MAIN,
        vptr: [VPTR; 3],
        view_at: OFFSETS,
        begin_at: BEGIN,
        end_at: END,
        cap_at: CAP,
        index_at: INDEX,
    })
}

/// The firmware calls, recorded; `during_alloc` is what another task does while the allocation waits.
#[derive(Default)]
struct Calls<'a> {
    asked: u32,
    blocks: u32,
    empty_heap: bool,
    set: Vec<(u32, u32)>,
    invalidated: Vec<u32>,
    during_alloc: Option<Box<dyn FnMut() + 'a>>,
}

impl ViewCalls for Calls<'_> {
    fn alloc(&mut self, bytes: u32) -> u32 {
        if let Some(other) = self.during_alloc.as_mut() {
            other();
        }
        self.asked += 1;
        if self.empty_heap {
            return 0;
        }
        self.blocks += 1;
        HEAP + bytes * (self.blocks - 1)
    }
    fn set_page(&mut self, _kind: EffectView, view: u32, index: u32) {
        self.set.push((view, index));
    }
    fn invalidate(&mut self, view: u32) {
        self.invalidated.push(view);
    }
}

fn placed(routes: [Option<Route>; MAX_FX_TEST]) -> Placed {
    Placed {
        first: 33,
        slots: 4,
        routes,
    }
}

const MAX_FX_TEST: usize = dkrt_abi::dsp::MAX_FX;
const NONE: [Option<Route>; MAX_FX_TEST] = [None; MAX_FX_TEST];

fn one(route: Route) -> Placed {
    let mut r = NONE;
    r[0] = Some(route);
    placed(r)
}

fn list(core: &FakeCore, i: usize) -> Vec<u32> {
    unsafe {
        let (begin, end) = (core.rd(view(i) + BEGIN), core.rd(view(i) + END));
        (begin..end).step_by(4).map(|a| core.rd(a)).collect()
    }
}

fn index(core: &FakeCore, i: usize) -> u32 {
    unsafe { core.rd(view(i) + INDEX) }
}

fn show(core: &FakeCore, i: usize, index: u32) {
    unsafe { core.wr(view(i) + INDEX, index) }
}

fn apply(core: &FakeCore, calls: &mut Calls<'_>, placed: &Placed) {
    unsafe { views().apply(core, calls, placed) }
}

#[test]
fn an_effect_grows_its_views_and_its_leaving_shrinks_them() {
    let core = core();
    let mut calls = Calls::default();
    apply(&core, &mut calls, &one(Route::Send));
    assert_eq!(list(&core, 0), [12, 37]);
    assert_eq!(list(&core, 1), [13, 14, 15, 33]);
    assert_eq!(list(&core, MASTER), STOCK[MASTER]);
    assert_eq!(calls.invalidated, [view(0), view(1)]);
    // the route changes: the page moves, and the views keep their buffers
    apply(&core, &mut calls, &one(Route::Master));
    assert_eq!(list(&core, 0), STOCK[0]);
    assert_eq!(list(&core, 1), STOCK[1]);
    assert_eq!(list(&core, MASTER), [16, 17, 18, 19, 20, 33]);
    apply(&core, &mut calls, &placed(NONE));
    for (i, stock) in STOCK.iter().enumerate() {
        assert_eq!(list(&core, i), *stock);
    }
    assert_eq!(calls.blocks, 3, "one buffer for each view, ever");
}

#[test]
fn the_stock_buffer_keeps_its_words() {
    // a reader of another task that took `begin` before the change still reads the stock pages
    let core = core();
    apply(&core, &mut Calls::default(), &one(Route::Master));
    let old: Vec<u32> = (0..5)
        .map(|n| unsafe { core.rd(stock_buffer(MASTER) + 4 * n) })
        .collect();
    assert_eq!(old, STOCK[MASTER]);
    assert_ne!(
        unsafe { core.rd(view(MASTER) + BEGIN) },
        stock_buffer(MASTER)
    );
}

#[test]
fn the_shown_page_is_kept_and_a_page_that_leaves_gives_way_to_the_one_before_it() {
    let core = core();
    let mut calls = Calls::default();
    show(&core, MASTER, 4);
    apply(&core, &mut calls, &one(Route::Master));
    assert_eq!(index(&core, MASTER), 4, "the page is still there");
    assert!(calls.set.is_empty());
    show(&core, MASTER, 5);
    apply(&core, &mut calls, &placed(NONE));
    assert_eq!(index(&core, MASTER), 4);
    assert_eq!(calls.set, [(view(MASTER), 4)]);
}

#[test]
fn a_second_run_changes_nothing() {
    let core = core();
    let mut calls = Calls::default();
    apply(&core, &mut calls, &one(Route::Send));
    let from = core.calls().len();
    let seen = (calls.blocks, calls.invalidated.len());
    apply(&core, &mut calls, &one(Route::Send));
    assert_eq!((calls.blocks, calls.invalidated.len()), seen);
    assert!(!core
        .calls()
        .iter()
        .skip(from)
        .any(|c| matches!(c, dkrt_test_support::ServiceCall::Wr(..))));
}

#[test]
fn a_view_stays_as_it_was_without_memory() {
    let core = core();
    let mut calls = Calls {
        empty_heap: true,
        ..Calls::default()
    };
    apply(&core, &mut calls, &one(Route::Master));
    assert_eq!(list(&core, MASTER), STOCK[MASTER]);
    assert!(calls.invalidated.is_empty());
    calls.empty_heap = false;
    apply(&core, &mut calls, &one(Route::Master));
    assert_eq!(list(&core, MASTER), [16, 17, 18, 19, 20, 33]);
}

#[test]
fn a_set_page_of_another_task_while_the_allocation_waits_is_not_lost() {
    let core = core();
    show(&core, MASTER, 3);
    let mut calls = Calls {
        during_alloc: Some(Box::new(|| show(&core, MASTER, 0))),
        ..Calls::default()
    };
    apply(&core, &mut calls, &one(Route::Master));
    assert_eq!(index(&core, MASTER), 0);
}

#[test]
fn a_refused_buffer_is_asked_for_once_and_not_for_the_other_views() {
    let core = core();
    let mut calls = Calls {
        empty_heap: true,
        ..Calls::default()
    };
    // a send effect changes the key view and the FUNC+FX view
    apply(&core, &mut calls, &one(Route::Send));
    assert_eq!(calls.asked, 1);
}

#[test]
fn a_view_of_another_class_is_left_out_and_the_others_get_their_pages() {
    let core = core();
    unsafe { core.wr(view(1), VPTR + 4) };
    apply(&core, &mut Calls::default(), &one(Route::Send));
    assert_eq!(list(&core, 0), [12, 37]);
    assert_eq!(list(&core, 1), STOCK[1]);
}

#[test]
fn a_main_screen_is_new_until_an_apply_reached_it() {
    let core = core();
    let mut views = views();
    unsafe { core.wr(MAIN, 0) };
    assert!(!unsafe { views.has_new_screen(&core) });
    // nothing is built yet: an apply does nothing and the screen that comes is still new
    unsafe { views.apply(&core, &mut Calls::default(), &one(Route::Master)) };
    unsafe { core.wr(MAIN, SCREEN) };
    assert!(unsafe { views.has_new_screen(&core) });
    unsafe { views.apply(&core, &mut Calls::default(), &one(Route::Master)) };
    assert!(!unsafe { views.has_new_screen(&core) });
    assert_eq!(list(&core, MASTER), [16, 17, 18, 19, 20, 33]);
}
