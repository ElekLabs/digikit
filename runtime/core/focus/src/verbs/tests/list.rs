//! The list component through the C verbs: rows the module gives on every call, headers the cursor never rests on, one list to a view, and a view that cannot be read.
use super::*;
use crate::list::CBrowserView;
use crate::{add_list, list_select, list_selected, list_shown, list_top};

/// `dk_browser_item` as the module builds it: rows 0 and 3 are group headers.
#[repr(C)]
#[derive(Clone, Copy)]
struct Item {
    texts: [*const u8; 5],
    header: i32,
}

fn items(n: usize) -> Vec<Item> {
    (0..n)
        .map(|i| Item {
            texts: [core::ptr::null(); 5],
            header: i32::from(i == 0 || i == 3),
        })
        .collect()
}

fn view(items: &[Item]) -> CBrowserView {
    // the layout of `dk_browser_view_make`
    CBrowserView::for_test(items.as_ptr().cast(), items.len() as u32)
}

fn list_rig() -> (Rig, i32) {
    let mut rig = Rig::new(Vec::new());
    rig.init();
    let id = unsafe { add_list(&rig.host, rig.state()) };
    (rig, id)
}

fn send_rows(rig: &Rig, rows: &CBrowserView, event: CEvent) -> CRoute {
    let sources = CSources::new(core::ptr::null(), rows);
    let mut out = CRoute::default();
    unsafe { route(&rig.host, rig.state(), &event, &sources, &mut out) };
    out
}

fn down() -> CEvent {
    key(keys::DOWN, true)
}

#[test]
fn a_list_moves_over_the_rows_of_the_call_and_skips_headers() {
    let (rig, id) = list_rig();
    assert_eq!(id, 0);
    let rows = items(6);
    let view = view(&rows);
    // the cursor starts on header 0: it settles on row 1, then the move lands on 2
    let out = send_rows(&rig, &view, down());
    assert_eq!((out.handled, out.kind, out.action), (1, 2, 5));
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view) },
        2
    );
    // 3 is a header: the next move lands on 4
    send_rows(&rig, &view, down());
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view) },
        4
    );
    assert!(rig.refusals().is_empty());
}

#[test]
fn a_tap_of_yes_picks_the_row_and_no_goes_back() {
    let (rig, id) = list_rig();
    let rows = items(6);
    let view = view(&rows);
    send_rows(&rig, &view, key(keys::YES, true));
    let out = send_rows(&rig, &view, tap(keys::YES));
    assert_eq!((out.action, out.arg0), (6, 1));
    send_rows(&rig, &view, key(keys::NO, true));
    assert_eq!(send_rows(&rig, &view, tap(keys::NO)).action, 7);
    let _ = id;
}

fn tap(code: u32) -> CEvent {
    CEvent {
        kind: INPUT_KEY,
        control: code,
        flags: dkrt_sdk::input::INPUT_FLAG_TAP,
        delta: 0,
        coarse: 0,
    }
}

#[test]
fn the_rows_may_change_between_calls_and_the_cursor_follows_them() {
    let (rig, id) = list_rig();
    let many = items(6);
    let view_many = view(&many);
    unsafe { list_select(&rig.host, rig.state(), id, &view_many, 5) };
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view_many) },
        5
    );
    // the list shrinks to two rows: the cursor goes to the last one that can be selected, with no event
    let few = items(2);
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view(&few)) },
        1
    );
    // selecting a header goes to the nearest row after it
    unsafe { list_select(&rig.host, rig.state(), id, &view_many, 3) };
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view_many) },
        4
    );
}

#[test]
fn the_rows_the_draw_shows_are_the_page_of_a_func_move() {
    let (rig, id) = list_rig();
    let rows = items(12);
    let view = view(&rows);
    unsafe { list_shown(&rig.host, rig.state(), id, 3) };
    let mut ev = down();
    ev.flags |= dkrt_sdk::input::INPUT_FLAG_FUNC;
    send_rows(&rig, &view, ev);
    // 0 is a header: settled on 1, then a page of 3 lands on 4
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view) },
        4
    );
}

/// A view that draws its own rows reads the first one: the window keeps the cursor inside the rows it shows.
#[test]
fn the_first_row_keeps_the_cursor_inside_the_rows_the_draw_shows() {
    let (rig, id) = list_rig();
    let rows = items(6);
    let view = view(&rows);
    unsafe { list_shown(&rig.host, rig.state(), id, 2) };
    for _ in 0..3 {
        send_rows(&rig, &view, down());
        let cursor = unsafe { list_selected(&rig.host, rig.state(), id, &view) };
        let top = unsafe { list_top(&rig.host, rig.state(), id) };
        assert!((top..top + 2).contains(&cursor), "row {cursor} from {top}");
    }
    // a smaller box brings the window to the cursor
    unsafe { list_shown(&rig.host, rig.state(), id, 1) };
    assert_eq!(unsafe { list_top(&rig.host, rig.state(), id) }, unsafe {
        list_selected(&rig.host, rig.state(), id, &view)
    });
    assert_eq!(unsafe { list_top(&rig.host, rig.state(), -1) }, 0);
}

#[test]
fn a_second_list_is_refused_and_the_focus_is_as_it_was() {
    let (rig, id) = list_rig();
    assert_eq!(id, 0);
    assert_eq!(unsafe { add_list(&rig.host, rig.state()) }, -1);
    assert_eq!(rig.refusals(), ["dk_focus 2nd list"]);
}

#[test]
fn a_view_that_cannot_be_read_is_refused_and_changes_nothing() {
    let (rig, id) = list_rig();
    let rows = items(4);
    let mut bad = view(&rows);
    // a list with no rows source: refused, not handled
    let out = {
        let sources = CSources::new(core::ptr::null(), core::ptr::null());
        let mut out = CRoute::default();
        unsafe { route(&rig.host, rig.state(), &down(), &sources, &mut out) };
        out
    };
    assert_eq!(out.handled, 0);
    // a view built by an older header than the first version, and one with a stride below an item
    bad.size = 4;
    assert_eq!(send_rows(&rig, &bad, down()).handled, 0);
    let mut stride = view(&rows);
    stride.item_size = 4;
    assert_eq!(send_rows(&rig, &stride, down()).handled, 0);
    // items that are null with rows to read
    let mut empty = view(&rows);
    empty.items = core::ptr::null();
    assert_eq!(send_rows(&rig, &empty, down()).handled, 0);
    assert_eq!(
        rig.refusals(),
        [
            "dk_focus no rows",
            "dk_focus rows size",
            "dk_focus item size",
            "dk_focus no items"
        ]
    );
    // nothing moved
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view(&rows)) },
        1
    );
}

#[test]
fn a_list_that_is_not_there_is_refused_by_its_verbs() {
    let (rig, _) = list_rig();
    let rows = items(2);
    let view = view(&rows);
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), 3, &view) },
        0
    );
    unsafe { list_shown(&rig.host, rig.state(), -1, 3) };
    assert_eq!(rig.refusals(), ["dk_focus component", "dk_focus component"]);
}

#[test]
fn the_list_pushes_its_chords_to_the_pool() {
    let (rig, _) = list_rig();
    let last = rig.host.pushes.borrow().last().cloned().unwrap();
    assert_eq!(last.0, dkcontrols::ListCursor::CHORDS.to_vec());
    assert!(!last.1);
}

/// A module whose rows are built one at a time: row 0 and 3 are headers, and the function counts the rows it was asked for.
struct Source {
    asked: core::cell::Cell<u32>,
}

unsafe extern "C" fn build(arg: *mut u8, index: u32, out: *mut crate::list::CBrowserItemForTest) {
    let source = &*(arg as *const Source);
    source.asked.set(source.asked.get() + 1);
    (*out).set_header(index == 0 || index == 3);
}

#[test]
fn a_list_of_a_row_function_asks_only_for_the_rows_the_cursor_looks_at() {
    let (rig, id) = list_rig();
    let source = Source {
        asked: core::cell::Cell::new(0),
    };
    // 100000 rows in all and no array: the module builds none of them
    let mut view = CBrowserView::for_test(core::ptr::null(), 100_000);
    view.arg = &source as *const Source as *mut u8;
    view.item = Some(build);
    let out = send_rows(&rig, &view, down());
    assert_eq!((out.handled, out.kind, out.action), (1, 2, 5));
    // the cursor started on header 0 and settled on 1, then moved to 2: it asked a few rows, never the list
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view) },
        2
    );
    assert!(source.asked.get() < 20, "asked {}", source.asked.get());
    unsafe { list_select(&rig.host, rig.state(), id, &view, 3) };
    assert_eq!(
        unsafe { list_selected(&rig.host, rig.state(), id, &view) },
        4
    );
    assert!(rig.refusals().is_empty());
}
