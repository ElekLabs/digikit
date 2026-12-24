use super::*;
use crate::cells::CCell;
use crate::route::Sources as CSources;
use core::cell::{Cell as StdCell, RefCell};
use core::mem::MaybeUninit;
use dkcontrols::CellPage;
use dkrt_sdk::input::{INPUT_ENCODER, INPUT_FLAG_DOWN, INPUT_KEY};
use dkrt_sdk::{keys, rows};

/// The device whose feel table the stock roles use in these tests.
const DEVICE: u32 = 2;
/// One settle period of the knob motion and the peek: 4 s of the 1500 a second block clock.
const PEEK_BLOCKS: u32 = 4 * 1500;

#[derive(Default)]
struct FakeHost {
    now: StdCell<u32>,
    refused: RefCell<Vec<(&'static str, u32)>>,
    /// Every chord push the pool got: the list it would read at the pointer and `modal`.
    pushes: RefCell<Vec<(Vec<dkcontrols::Chord>, bool)>>,
    /// What the pool answers a push.
    push_status: StdCell<i32>,
}

impl Host for FakeHost {
    fn now(&self) -> u32 {
        self.now.get()
    }
    fn device(&self) -> u32 {
        DEVICE
    }
    fn set_view_chords(&self, _view: *mut u8, chords: *const u8, count: u32, modal: bool) -> i32 {
        // what the pool reads: `count` chords of the `dk_chord` layout at `chords` (null with 0 for none)
        let list = if count == 0 {
            assert!(chords.is_null(), "the empty list is the null pointer");
            Vec::new()
        } else {
            unsafe {
                core::slice::from_raw_parts(chords.cast::<dkcontrols::Chord>(), count as usize)
            }
            .to_vec()
        };
        self.pushes.borrow_mut().push((list, modal));
        self.push_status.get()
    }
    fn refused(&self, what: &'static str, value: u32) {
        self.refused.borrow_mut().push((what, value));
    }
}

/// The cells of a page, as the module's `cell` callback fills them.
struct Module {
    cells: RefCell<Vec<CCell>>,
}

unsafe extern "C" fn count(arg: *mut u8) -> u32 {
    (*(arg as *const Module)).cells.borrow().len() as u32
}

unsafe extern "C" fn cell(arg: *mut u8, index: u32, out: *mut CCell) {
    *out = (*(arg as *const Module)).cells.borrow()[index as usize];
}

fn number(min: i32, max: i32, value: i32, feel: u32) -> CCell {
    CCell {
        is_choice: 0,
        min,
        max,
        value,
        feel,
    }
}

const STEPPED: u32 = dkcontrols::FEEL_STEPPED;

struct Rig {
    host: FakeHost,
    state: Box<core::cell::UnsafeCell<MaybeUninit<FocusState>>>,
    module: Module,
}

impl Rig {
    fn new(cells: Vec<CCell>) -> Rig {
        Rig {
            host: FakeHost::default(),
            state: Box::new(core::cell::UnsafeCell::new(MaybeUninit::zeroed())),
            module: Module {
                cells: RefCell::new(cells),
            },
        }
    }

    fn state(&self) -> *mut FocusState {
        self.state.get().cast()
    }

    fn cells(&self) -> CCells {
        CCells {
            arg: &self.module as *const Module as *mut u8,
            count: Some(count),
            cell: Some(cell),
        }
    }

    fn init(&mut self) {
        unsafe {
            init(
                &self.host,
                self.state(),
                core::ptr::null_mut(),
                core::mem::size_of::<FocusState>() as u32,
            )
        };
    }

    fn add(&mut self, own_page_key: u32) -> i32 {
        let cells = self.cells();
        unsafe { add_cells(&self.host, self.state(), own_page_key, &cells) }
    }

    fn send(&mut self, event: CEvent) -> CRoute {
        let cells = self.cells();
        let sources = CSources::new(&cells, core::ptr::null());
        let mut out = CRoute::default();
        unsafe { route(&self.host, self.state(), &event, &sources, &mut out) };
        out
    }

    fn refusals(&self) -> Vec<&'static str> {
        self.host.refused.borrow().iter().map(|r| r.0).collect()
    }
}

fn turn(encoder: u32, delta: i32) -> CEvent {
    CEvent {
        kind: INPUT_ENCODER,
        control: encoder,
        flags: 0,
        delta,
        coarse: 0,
    }
}

fn key(key: u32, down: bool) -> CEvent {
    CEvent {
        kind: INPUT_KEY,
        control: key,
        flags: if down { INPUT_FLAG_DOWN } else { 0 },
        delta: 0,
        coarse: 0,
    }
}

fn stepped(n: usize) -> Vec<CCell> {
    (0..n).map(|i| number(0, 15, i as i32, STEPPED)).collect()
}

#[test]
fn an_uninitialised_state_is_refused_by_every_verb() {
    let mut rig = Rig::new(stepped(2));
    assert_eq!(rig.add(6), -1);
    assert_eq!(rig.send(turn(0, 1)).handled, 0);
    let state = rig.state();
    assert_eq!(unsafe { peeked_cell(&rig.host, state, 0, 2) }, -1);
    assert_eq!(unsafe { cells_page(&rig.host, state, 0, 2) }, 0);
    assert_eq!(rig.refusals(), ["dk_focus no init"; 4]);
}

#[test]
fn a_null_state_cells_or_out_is_refused() {
    let host = FakeHost::default();
    unsafe {
        init(&host, core::ptr::null_mut(), core::ptr::null_mut(), 4096);
        assert_eq!(
            add_cells(&host, core::ptr::null_mut(), 6, core::ptr::null()),
            -1
        );
        route(
            &host,
            core::ptr::null_mut(),
            core::ptr::null(),
            core::ptr::null(),
            core::ptr::null_mut(),
        );
    }
    let mut rig = Rig::new(stepped(1));
    rig.init();
    let state = rig.state();
    assert_eq!(
        unsafe { add_cells(&rig.host, state, 6, core::ptr::null()) },
        -1
    );
    assert_eq!(rig.refusals(), ["dk_focus no cells"]);
    assert_eq!(host.refused.borrow().len(), 3);
}

#[test]
fn a_turn_changes_the_cell_by_its_feel_and_the_module_owns_the_value() {
    let mut rig = Rig::new(stepped(2));
    rig.init();
    assert_eq!(rig.add(6), 0);
    // a resting knob swallows its first event, as stock does; then 6 counts are a step
    assert_eq!(rig.send(turn(1, 8)).action, 4);
    let out = rig.send(turn(1, 6));
    assert_eq!(
        (
            out.handled,
            out.component,
            out.kind,
            out.action,
            out.arg0,
            out.arg1
        ),
        (1, 0, 1, 1, 1, 2)
    );
    // the module refused: its value stays, so the next turn starts from it (after the lockout of the step)
    let out = rig.send(turn(1, 40));
    assert_eq!(out.action, 4);
    let out = rig.send(turn(1, 6));
    assert_eq!((out.action, out.arg0, out.arg1), (1, 1, 2));
    // an encoder with no cell is consumed
    let out = rig.send(turn(3, 1));
    assert_eq!((out.handled, out.action), (1, 4));
    assert!(rig.refusals().is_empty());
}

#[test]
fn a_stock_role_steps_in_module_words_by_the_device_feel() {
    let mut rig = Rig::new(vec![number(0, 127 * 256, 64 * 256, rows::ROW_ENCODER)]);
    rig.init();
    rig.add(6);
    // the stock encoder swallows the first counts of a resting knob (finding 201)
    for _ in 0..8 {
        rig.send(turn(0, 1));
        rig.send(turn(0, -1));
    }
    let out = rig.send(turn(0, 12));
    assert_eq!(out.action, 1);
    assert!(
        out.arg1 > 64 * 256,
        "a turn of 12 counts right goes up: {}",
        out.arg1
    );
    assert!(
        out.arg1 % 256 == 0 && out.arg1 < 64 * 256 + 8 * 256,
        "by a few units: {}",
        out.arg1
    );
}

#[test]
fn a_choice_and_a_switch_take_the_stepped_feel() {
    let mut rig = Rig::new(vec![
        CCell {
            is_choice: 1,
            min: 0,
            max: 3,
            value: 0,
            feel: STEPPED,
        },
        number(0, 1, 0, STEPPED),
    ]);
    rig.init();
    rig.add(6);
    for encoder in [0, 1] {
        assert_eq!(rig.send(turn(encoder, 8)).action, 4);
        let out = rig.send(turn(encoder, 6));
        assert_eq!((out.action, out.arg0, out.arg1), (1, encoder as i32, 1));
    }
}

#[test]
fn the_peek_follows_the_turn_and_ends_by_the_clock_alone() {
    let mut rig = Rig::new(stepped(6));
    rig.init();
    let id = rig.add(6);
    let state = rig.state();
    let peeked = |rig: &Rig| unsafe { peeked_cell(&rig.host, state, id, 6) };
    assert_eq!(peeked(&rig), -1);
    rig.send(turn(2, 1));
    assert_eq!(peeked(&rig), 2);
    // a turn of another cell moves the peek
    rig.send(turn(1, 1));
    assert_eq!(peeked(&rig), 1);
    // no event: the clock ends it
    rig.host.now.set(PEEK_BLOCKS / 2);
    assert_eq!(peeked(&rig), 1);
    rig.host.now.set(PEEK_BLOCKS * 2);
    assert_eq!(peeked(&rig), -1);
    assert!(rig.refusals().is_empty());
}

#[test]
fn left_and_right_change_pages_and_the_page_shrinks_with_the_cells() {
    let mut rig = Rig::new(stepped(6));
    rig.init();
    let id = rig.add(6);
    let state = rig.state();
    assert_eq!(unsafe { cells_page(&rig.host, state, id, 6) }, 0);
    let out = rig.send(key(keys::RIGHT, true));
    assert_eq!((out.handled, out.action), (1, 2));
    assert_eq!(unsafe { cells_page(&rig.host, state, id, 6) }, 1);
    // the page's encoders now turn cells 4 and 5
    rig.send(turn(1, 8));
    assert_eq!(rig.send(turn(1, 6)).arg0, 5);
    // the release of the key it took is its too
    assert_eq!(rig.send(key(keys::RIGHT, false)).handled, 1);
    // fewer cells pull the page back with no event
    assert_eq!(unsafe { cells_page(&rig.host, state, id, 3) }, 0);
}

#[test]
fn page_yes_no_and_the_page_keys_pass_to_the_module() {
    let mut rig = Rig::new(stepped(6));
    rig.init();
    rig.add(6);
    for k in [
        keys::PAGE,
        keys::YES,
        keys::NO,
        keys::SRC,
        keys::TRIG1,
        keys::PLAY,
    ] {
        assert_eq!(rig.send(key(k, true)).handled, 0, "key {k}");
        assert_eq!(rig.send(key(k, false)).handled, 0, "release of key {k}");
    }
}

#[test]
fn a_page_that_owns_its_page_key_takes_it() {
    let mut rig = Rig::new(stepped(6));
    rig.init();
    rig.add(0);
    assert_eq!(rig.send(key(keys::PAGE_TRIG, true)).handled, 1);
    assert_eq!(rig.send(key(keys::SRC, true)).handled, 0);
}

#[test]
fn a_range_that_cannot_fit_its_feel_is_refused_when_added_and_when_it_changes() {
    // 0 to 15 on a stock role would jump to its end on the first detent
    let mut rig = Rig::new(vec![number(0, 15, 0, rows::ROW_ENCODER)]);
    rig.init();
    assert_eq!(rig.add(6), -1);
    assert_eq!(rig.refusals(), ["dk_cell range"]);
    // the focus is as it was: the same cells with a fitting feel are added
    rig.module.cells.borrow_mut()[0].feel = STEPPED;
    assert_eq!(rig.add(6), 0);
    // the range changes after: refused, nothing handled
    rig.module.cells.borrow_mut()[0].feel = rows::ROW_ENCODER;
    assert_eq!(rig.send(turn(0, 1)).handled, 0);
    assert_eq!(rig.refusals(), ["dk_cell range", "dk_cell range"]);
}

#[test]
fn a_cell_that_cannot_be_read_is_refused_with_its_index() {
    let mut rig = Rig::new(vec![number(0, 15, 0, STEPPED), number(0, 15, 0, 0x2ff)]);
    rig.init();
    assert_eq!(rig.add(6), -1);
    assert_eq!(rig.host.refused.borrow()[0], ("dk_cell feel", 1));
    rig.module.cells.borrow_mut()[1] = CCell {
        is_choice: 1,
        min: 0,
        max: 0,
        value: 0,
        feel: STEPPED,
    };
    assert_eq!(rig.add(6), -1);
    assert_eq!(rig.host.refused.borrow()[1], ("dk_cell labels", 1));
    rig.module.cells.borrow_mut()[1].is_choice = 7;
    assert_eq!(rig.add(6), -1);
    assert_eq!(rig.host.refused.borrow()[2], ("dk_cell is_choice", 1));
}

#[test]
fn a_full_focus_and_a_bad_page_key_are_refused() {
    let mut rig = Rig::new(stepped(1));
    rig.init();
    assert_eq!(rig.add(7), -1);
    for expected in 0..4 {
        assert_eq!(rig.add(6), expected);
    }
    assert_eq!(rig.add(6), -1);
    assert_eq!(rig.refusals(), ["dk_focus page key", "dk_focus full"]);
}

/// The growth rule of `dk_focus`: a module built with a smaller struct than this runtime's state is refused before one byte is written, and logged; the same block with room is initialised.
#[test]
fn a_struct_smaller_than_the_state_is_refused_and_left_untouched() {
    let mut rig = Rig::new(stepped(1));
    let need = core::mem::size_of::<FocusState>() as u32;
    unsafe {
        core::ptr::write_bytes(rig.state().cast::<u8>(), 0xA5, need as usize);
        init(&rig.host, rig.state(), core::ptr::null_mut(), need - 1);
        let bytes = core::slice::from_raw_parts(rig.state().cast::<u8>(), need as usize);
        assert!(bytes.iter().all(|b| *b == 0xA5), "a refused init wrote");
    }
    assert_eq!(rig.refusals(), ["dk_focus size"]);
    assert_eq!(rig.add(6), -1);
    rig.init();
    assert_eq!(rig.add(6), 0);
}

#[test]
fn init_again_is_an_empty_focus() {
    let mut rig = Rig::new(stepped(1));
    rig.init();
    assert_eq!(rig.add(6), 0);
    rig.init();
    assert_eq!(rig.send(turn(0, 1)).handled, 0);
    assert_eq!(rig.add(6), 0);
}

#[test]
fn a_cells_component_without_cells_is_refused_and_an_unknown_component_too() {
    let mut rig = Rig::new(stepped(2));
    rig.init();
    let id = rig.add(6);
    let state = rig.state();
    let mut out = CRoute::default();
    let none = CSources::new(core::ptr::null(), core::ptr::null());
    unsafe { route(&rig.host, state, &turn(0, 1), &none, &mut out) };
    assert_eq!(out.handled, 0);
    assert_eq!(unsafe { peeked_cell(&rig.host, state, id + 1, 2) }, -1);
    assert_eq!(unsafe { cells_page(&rig.host, state, -1, 2) }, 0);
    assert_eq!(
        rig.refusals(),
        [
            "dk_focus no cells",
            "dk_focus component",
            "dk_focus component"
        ]
    );
}

/// The chords of the focused component as the pool got them last, and whether it is modal.
fn pushed(rig: &Rig) -> (Vec<dkcontrols::Chord>, bool) {
    rig.host.pushes.borrow().last().expect("no push").clone()
}

#[test]
fn an_empty_focus_pushes_the_empty_list_and_the_first_component_its_chords() {
    let mut rig = Rig::new(stepped(2));
    rig.init();
    assert_eq!(pushed(&rig), (vec![], false));
    assert_eq!(rig.add(6), 0);
    assert_eq!(pushed(&rig), (CellPage::CHORDS.to_vec(), false));
    // a second component does not take the focus: nothing to push
    rig.add(6);
    assert_eq!(rig.host.pushes.borrow().len(), 2);
    // init again is an empty focus again, and says so to the pool
    rig.init();
    assert_eq!(pushed(&rig), (vec![], false));
}

#[test]
fn a_page_that_owns_its_page_key_pushes_the_list_with_that_key() {
    let mut rig = Rig::new(stepped(2));
    rig.init();
    rig.add(0);
    let (list, _) = pushed(&rig);
    assert_eq!(list.len(), CellPage::CHORDS.len() + 1);
    assert_eq!(
        list.last(),
        Some(&dkcontrols::Chord::new(dkcontrols::Control::Page(0), 0, 0))
    );
}

#[test]
fn a_refused_push_is_logged_and_the_focus_stands() {
    let mut rig = Rig::new(stepped(2));
    rig.host.push_status.set(-30);
    rig.init();
    assert_eq!(rig.add(6), 0, "the component is added");
    assert_eq!(rig.refusals(), ["dk_focus chords"; 2]);
    assert_eq!(rig.host.refused.borrow()[0].1, -30i32 as u32);
    // the pool takes the next push
    rig.host.push_status.set(0);
    rig.init();
    assert_eq!(rig.add(6), 0);
    assert_eq!(rig.refusals().len(), 2);
    assert_eq!(rig.send(turn(0, 1)).handled, 1);
}

/// Every verb that moves the focus pushes through the sink the glue builds: the chords of the new holder, and `modal` for a dialog.
#[test]
fn the_sink_pushes_every_change_of_the_focus_and_a_dialog_is_modal() {
    use crate::chord_push::ChordPush;
    use dkcontrols::{Component, ComponentId, DialogResult, Focus, ListCursor, TurnCurve};
    let host = FakeHost::default();
    let mut sink = ChordPush::new(&host, core::ptr::null_mut());
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let list = Component::List(ListCursor::new(5, 3, 16, TurnCurve::placeholder()));
    focus.add(list, &mut sink).unwrap();
    focus
        .add(Component::Dialog(DialogResult::confirm(false)), &mut sink)
        .unwrap();
    focus.focus_next(&mut sink).unwrap();
    focus.focus_previous(&mut sink).unwrap();
    focus.set(ComponentId::new(1), &mut sink).unwrap();
    let list_chords = ListCursor::CHORDS.to_vec();
    let dialog_chords = DialogResult::CONFIRM_CHORDS.to_vec();
    assert_eq!(
        *host.pushes.borrow(),
        [
            (vec![], false),
            (list_chords.clone(), false),
            (dialog_chords.clone(), true),
            (list_chords, false),
            (dialog_chords, true),
        ]
    );
}

#[test]
fn a_sources_bundle_that_is_missing_or_too_small_is_refused_before_it_is_read() {
    let mut rig = Rig::new(stepped(2));
    rig.init();
    rig.add(6);
    let state = rig.state();
    let mut out = CRoute::default();
    unsafe { route(&rig.host, state, &turn(0, 1), core::ptr::null(), &mut out) };
    assert_eq!(out.handled, 0);
    // a bundle of 4 bytes: only its `size` word exists, and no other field may be read
    let small: u32 = 4;
    unsafe {
        route(
            &rig.host,
            state,
            &turn(0, 1),
            (&small as *const u32).cast(),
            &mut out,
        )
    };
    assert_eq!(out.handled, 0);
    assert_eq!(rig.refusals(), ["dk_focus no src", "dk_focus src size"]);
    assert_eq!(rig.host.refused.borrow()[1].1, 4);
    // the call changed nothing: a good bundle turns the cell
    assert_eq!(rig.send(turn(0, 1)).handled, 1);
}

mod list;
