use super::*;
use crate::native_page::track_machine::TrackMachine;
use crate::native_page::{View, FLAG_STOCK_OVERLAY, FLAG_WIDE_CANVAS};
use core::cell::Cell;
use dkrt_test_support::FakeCore;

/// The type of the module below, and a type without one.
const MODULE: i32 = 3;
const STOCK: i32 = 1;

/// One module declaration: an overlay page 0 (START on encoder 4) and a second page 1 (START on 4, a local control on 6, END on 7), as SHOT declares them.
fn fill(t: &mut PageTable) {
    let mut first = [[0u32; 3]; 8];
    first[0] = [1, 40, 0];
    first[1] = [1, 41, 4];
    let mut second = [[0u32; 3]; 8];
    second[0] = [1, 41, 4];
    second[1] = [2, 9, 6];
    second[2] = [1, 42, 7];
    let reg = |t: &mut PageTable, index, flags, b: &[[u32; 3]; 8]| {
        t.register(
            MODULE as u32,
            index,
            2,
            flags,
            b"T",
            1,
            1,
            b,
            &[],
            0,
            false,
            Default::default(),
        )
        .unwrap()
    };
    reg(t, 0, FLAG_STOCK_OVERLAY, &first);
    reg(t, 1, FLAG_WIDE_CANVAS, &second);
}

/// The page vector and index as a view that serves every track keeps them.
struct Cursor {
    index: Cell<u32>,
    count: Cell<u32>,
    writes: Cell<u32>,
}
impl Cursor {
    fn at(index: u32, count: u32) -> Self {
        Cursor {
            index: Cell::new(index),
            count: Cell::new(count),
            writes: Cell::new(0),
        }
    }
}
impl PageCursor for Cursor {
    fn index(&self) -> u32 {
        self.index.get()
    }
    fn set_index(&self, index: u32) {
        self.index.set(index);
    }
    fn count(&self) -> u32 {
        self.count.get()
    }
    fn set_count(&self, count: u32) {
        self.writes.set(self.writes.get() + 1);
        self.count.set(count);
    }
}

#[test]
fn a_module_type_shows_the_stock_page_and_its_second_page() {
    let core = FakeCore::new();
    let mut t = PageTable::new(0);
    core.place(&mut t);
    fill(&mut t);
    let pages = SourcePages::new(&t);
    assert_eq!(pages.count(MODULE), 2);
    assert_eq!(pages.count(STOCK), 1, "a stock type keeps one page");
    assert_eq!(pages.count(-1), 1, "no track");
    assert!(pages.count(MODULE) <= SourcePages::CAPACITY);
}

#[test]
fn sync_sets_the_count_of_the_track_and_clamps_the_page() {
    let core = FakeCore::new();
    let mut t = PageTable::new(0);
    core.place(&mut t);
    fill(&mut t);
    let pages = SourcePages::new(&t);
    let view = Cursor::at(0, 1);
    pages.sync(MODULE, &view);
    assert_eq!((view.count.get(), view.index.get()), (2, 0));
    view.index.set(1);
    pages.sync(MODULE, &view);
    assert_eq!(view.index.get(), 1, "the second page stays");
    pages.sync(STOCK, &view);
    assert_eq!(
        (view.count.get(), view.index.get()),
        (1, 0),
        "a stock track clamps"
    );
    let writes = view.writes.get();
    pages.sync(STOCK, &view);
    assert_eq!(
        view.writes.get(),
        writes,
        "a right count is not written again"
    );
}

#[test]
fn the_codes_are_the_pages_own_and_a_stock_type_answers_none() {
    let core = FakeCore::new();
    let mut t = PageTable::new(0);
    core.place(&mut t);
    fill(&mut t);
    let pages = SourcePages::new(&t);
    assert_eq!(
        pages.code(MODULE, 0, 4),
        Some(41),
        "the overlay page's bindings decide the stock page's knobs"
    );
    assert_eq!(
        pages.code(STOCK, 0, 4),
        None,
        "a stock type keeps the firmware's codes"
    );
    assert_eq!(pages.code(MODULE, 1, 4), Some(41));
    assert_eq!(pages.code(MODULE, 1, 7), Some(42));
    assert_eq!(
        pages.code(MODULE, 1, 6),
        Some(0),
        "a local control maps to no code"
    );
    assert_eq!(
        pages.code(MODULE, 1, 2),
        Some(0),
        "an unbound knob maps to no code"
    );
    assert_eq!(pages.code(MODULE, 1, 8), None, "no such knob");
    assert_eq!(
        pages.code(STOCK, 1, 4),
        None,
        "a stock type has no second page"
    );
    assert_eq!(pages.code(-1, 1, 4), None);
}

/// A device that gives the machine page rows reads the table through its view; this one is its view of page `index`.
struct TableView {
    index: u32,
    ty: i32,
}
impl View for TableView {
    fn page_index(&self) -> u32 {
        self.index
    }
    fn page_count(&self) -> u32 {
        2
    }
    fn native_type(&self) -> i32 {
        self.ty
    }
    fn track(&self) -> u32 {
        0
    }
    fn value(&self, _: u32) -> i32 {
        0
    }
    fn invalidate(&self) {}
}

#[test]
fn one_declaration_gives_the_same_pages_and_codes_on_every_flow() {
    let core = FakeCore::new();
    let mut t = PageTable::new(0);
    core.place(&mut t);
    fill(&mut t);
    let pages = SourcePages::new(&t);
    // the flow of a device with page rows: the page the view shows, its count and its codes through the table
    let pair = t.page_count(MODULE as u32, 1);
    // the flow of a device with a live count: the same declaration through `SourcePages`
    assert_eq!(pages.count(MODULE), pair, "the same page count");
    for index in 0..2 {
        for knob in 0..8 {
            let through_table = t.code(&TableView { index, ty: MODULE }, knob);
            assert_eq!(
                pages.code(MODULE, index, knob),
                Some(through_table),
                "page {index} knob {knob}: the same code"
            );
        }
    }
    // a stock type: the table passes the stock mapper (-1), the live count shows its one page and answers none
    assert_eq!(
        t.code(
            &TableView {
                index: 1,
                ty: STOCK
            },
            4
        ),
        -1
    );
    assert_eq!(pages.count(STOCK), 1);
    assert_eq!(pages.code(STOCK, 1, 4), None);
}

#[test]
fn a_multi_track_edit_skips_a_track_without_the_page_and_never_takes_another_pages_code() {
    let core = FakeCore::new();
    let mut t = PageTable::new(0);
    core.place(&mut t);
    fill(&mut t);
    let pages = SourcePages::new(&t);
    let multi =
        |ty: i32, knob| TrackMachine::Usable(ty).multi_code(1, |ty| pages.code(ty, 1, knob));
    assert_eq!(multi(MODULE, 4), 41, "a track with the page: its code");
    assert_eq!(multi(STOCK, 4), SourcePages::SKIP, "a stock track: skipped");
    assert_eq!(multi(-1, 4), SourcePages::SKIP, "no track: skipped");
    assert_eq!(
        multi(MODULE, 2),
        SourcePages::SKIP,
        "an unbound knob: skipped"
    );
}
