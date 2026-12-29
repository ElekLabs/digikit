extern crate std;
use super::*;
use crate::{
    CellPage, ComponentAction, Control, DialogAction, DialogResult, DialogStep, EventFlags,
    ListAction, ListCursor, NoCells, PanelAction, PanelSide, Rows, ScrollAction, ScrollView,
    SidePanel, Sources, TextAction, TurnCurve,
};
use std::vec::Vec;

/// Records every push, so a test sees each one.
#[derive(Default)]
struct Sink(Vec<(&'static [Chord], bool)>);

impl ChordSink for Sink {
    fn set_chords(&mut self, chords: &'static [Chord], modal: bool) {
        self.0.push((chords, modal));
    }
}

impl Sink {
    fn last(&self) -> (&'static [Chord], bool) {
        *self.0.last().unwrap()
    }
}

fn tap(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::TAP))
}

fn release(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(0))
}

fn press(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::DOWN))
}

fn list() -> Component {
    Component::List(ListCursor::new(5, 3, 16, TurnCurve::placeholder()))
}

/// Five rows, all of them selectable: what a list component reads in these tests.
struct Five;

impl Rows for Five {
    fn count(&self) -> usize {
        5
    }

    fn selectable(&self, _row: usize) -> bool {
        true
    }
}

fn route(focus: &mut Focus, event: &ControlEvent) -> RouteResult {
    focus.route(0, event, 0, &Sources::none().with_rows(&Five))
}

fn single(component: Component) -> Focus {
    Focus::single(component, &mut Sink::default()).unwrap()
}

#[test]
fn the_focused_component_takes_what_its_behaviour_handles() {
    let mut focus = single(list());
    let id = focus.focused().unwrap();
    assert_eq!(
        route(&mut focus, &press(Control::Down)),
        RouteResult::HandledBy(id, ComponentAction::List(ListAction::Moved))
    );
    match focus.get(id) {
        Some(Component::List(l)) => assert_eq!(l.selected(), 1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_the_behaviour_leaves_falls_through_and_changes_nothing() {
    let mut focus = single(list());
    let before = focus;
    assert_eq!(
        route(&mut focus, &press(Control::Trig(3))),
        RouteResult::Unhandled
    );
    assert_eq!(focus, before);
}

#[test]
fn a_swallowing_dialog_is_handled_so_the_chain_stops_there() {
    let mut focus = single(Component::Dialog(DialogResult::confirm(false)));
    let id = focus.focused().unwrap();
    assert_eq!(
        route(&mut focus, &press(Control::Up)),
        RouteResult::HandledBy(id, ComponentAction::Dialog(DialogAction::Swallowed))
    );
    route(&mut focus, &press(Control::Yes));
    assert_eq!(
        route(&mut focus, &tap(Control::Yes)),
        RouteResult::HandledBy(
            id,
            ComponentAction::Dialog(DialogAction::Steps(
                DialogStep::Close,
                Some(DialogStep::Confirmed(true))
            ))
        )
    );
}

#[test]
fn only_the_focused_component_sees_the_event() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let a = focus.add(list(), &mut sink).unwrap();
    let b = focus.add(list(), &mut sink).unwrap();
    route(&mut focus, &press(Control::Down));
    assert!(matches!(focus.get(a), Some(Component::List(l)) if l.selected() == 1));
    assert!(matches!(focus.get(b), Some(Component::List(l)) if l.selected() == 0));
    focus.set(b, &mut sink).unwrap();
    route(&mut focus, &press(Control::Down));
    assert!(matches!(focus.get(b), Some(Component::List(l)) if l.selected() == 1));
}

#[test]
fn the_first_added_has_the_focus_and_next_and_previous_wrap() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    assert_eq!(focus.focused(), None);
    let a = focus.add(list(), &mut sink).unwrap();
    let b = focus
        .add(Component::Panel(SidePanel::new(PanelSide::Left)), &mut sink)
        .unwrap();
    let c = focus.add(list(), &mut sink).unwrap();
    assert_eq!(focus.focused(), Some(a));
    assert_eq!(focus.focus_next(&mut sink), Ok(b));
    assert_eq!(focus.focus_next(&mut sink), Ok(c));
    assert_eq!(focus.focus_next(&mut sink), Ok(a));
    assert_eq!(focus.focus_previous(&mut sink), Ok(c));
}

#[test]
fn an_empty_focus_routes_nothing_and_refuses_moves() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    assert_eq!(
        route(&mut focus, &press(Control::Down)),
        RouteResult::Unhandled
    );
    assert_eq!(focus.focus_next(&mut sink), Err(FocusError::NoComponent));
    assert_eq!(
        focus.focus_previous(&mut sink),
        Err(FocusError::NoComponent)
    );
    assert!(focus.focused_chords().is_empty());
}

#[test]
fn set_to_a_missing_component_fails_and_keeps_the_focus() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::single(list(), &mut sink).unwrap();
    let other = focus.add(list(), &mut sink).unwrap();
    focus.set(other, &mut sink).unwrap();
    let pushes = sink.0.len();
    assert_eq!(
        focus.set(ComponentId(5), &mut sink),
        Err(FocusError::NoComponent)
    );
    assert_eq!(focus.focused(), Some(other));
    assert_eq!(sink.0.len(), pushes, "a refusal pushes nothing");
}

#[test]
fn every_focus_change_pushes_the_chords_of_the_new_holder_and_so_does_init() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    assert_eq!(sink.last(), (&[][..], false));
    focus.add(list(), &mut sink).unwrap();
    assert_eq!(sink.last(), (ListCursor::CHORDS, false));
    focus
        .add(Component::Dialog(DialogResult::confirm(false)), &mut sink)
        .unwrap();
    // the focus did not change: nothing new to push
    assert_eq!(sink.0.len(), 2);
    focus.focus_next(&mut sink).unwrap();
    assert_eq!(sink.last(), (DialogResult::CONFIRM_CHORDS, true));
    focus.focus_previous(&mut sink).unwrap();
    assert_eq!(sink.last(), (ListCursor::CHORDS, false));
    focus.set(ComponentId(1), &mut sink).unwrap();
    assert_eq!(sink.last(), (DialogResult::CONFIRM_CHORDS, true));
    assert_eq!(sink.0.len(), 5);
}

#[test]
fn a_choice_dialog_pushes_the_chords_of_its_direction_and_is_modal() {
    let mut sink = Sink::default();
    Focus::<4, 1>::single(Component::Dialog(DialogResult::choice(3, true)), &mut sink).unwrap();
    assert_eq!(sink.last(), (DialogResult::VERTICAL_CHOICE_CHORDS, true));
    Focus::<4, 1>::single(Component::Dialog(DialogResult::choice(3, false)), &mut sink).unwrap();
    assert_eq!(sink.last(), (DialogResult::HORIZONTAL_CHOICE_CHORDS, true));
}

#[test]
fn a_full_focus_refuses_loudly_and_keeps_what_it_has() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    for _ in 0..FOCUS_CAPACITY {
        focus.add(list(), &mut sink).unwrap();
    }
    let before = focus;
    let pushes = sink.0.len();
    assert_eq!(focus.add(list(), &mut sink), Err(FocusError::Full));
    assert_eq!(focus, before);
    assert_eq!(sink.0.len(), pushes);
}

#[test]
fn the_capacity_is_a_parameter() {
    let mut sink = Sink::default();
    let mut focus = Focus::<1, 0>::new(&mut sink);
    focus.add(list(), &mut sink).unwrap();
    assert_eq!(focus.add(list(), &mut sink), Err(FocusError::Full));
}

#[test]
fn a_text_field_lives_beside_the_components_and_a_second_one_needs_room() {
    use crate::TextField;
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let id = focus
        .add_text(TextField::new(b"AB", false), &mut sink)
        .unwrap();
    assert_eq!(focus.text(id).unwrap().text(), b"AB");
    assert_eq!(sink.last(), (TextField::<FOCUS_TEXT>::CHORDS, false));
    let before = focus;
    assert_eq!(
        focus.add_text(TextField::new(b"C", false), &mut sink),
        Err(FocusError::Full)
    );
    assert_eq!(focus, before);
    route(&mut focus, &press(Control::Up));
    assert_eq!(focus.text(id).unwrap().text(), b"BB");
    assert_eq!(
        route(&mut focus, &press(Control::Yes)),
        RouteResult::HandledBy(id, ComponentAction::Text(TextAction::Ignored))
    );
}

#[test]
fn time_reaches_the_cell_page_even_when_it_has_no_focus() {
    use crate::{Cell, CellKind, Cells};
    struct One;
    impl Cells for One {
        fn count(&self) -> usize {
            1
        }
        fn cell(&self, _: usize) -> Cell {
            Cell {
                kind: CellKind::Number { min: 0, max: 16 },
                value: 0,
                curve: TurnCurve::per_count(),
            }
        }
    }
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let page = focus.add_cells(CellPage::new(), &One, &mut sink).unwrap();
    focus.add(list(), &mut sink).unwrap();
    focus.route(
        1000,
        &ControlEvent::turn(Control::Data(0), 1, false, false),
        0,
        &Sources::none().with_cells(&One),
    );
    assert!(matches!(focus.get(page), Some(Component::Cells(c)) if c.peeked(2000, 1) == Some(0)));
    focus.focus_next(&mut sink).unwrap();
    // 4 s of the block clock (1500 blocks a second) after the turn: the page lost the focus, its peek still ends on its own
    assert!(
        matches!(focus.get(page), Some(Component::Cells(c)) if c.peeked(1000 + 4 * 1500, 1).is_none())
    );
}

#[test]
fn a_cell_page_is_declared_with_its_cells_and_leaves_yes_to_the_module() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    focus
        .add_cells(CellPage::new(), &NoCells, &mut sink)
        .unwrap();
    assert_eq!(
        route(&mut focus, &press(Control::Yes)),
        RouteResult::Unhandled
    );
}

/// The trap of a check at the first turn: a cell whose range cannot fit its feel (a stock role steps 256 words, so 0 to 15 would jump to the end on the first detent) was found only
/// when somebody turned its knob. It is refused when the cells are declared, and nothing is added.
#[test]
fn a_cell_whose_range_cannot_fit_its_feel_is_refused_when_declared() {
    use crate::{Cell, CellKind};
    struct Cells2([Cell; 2]);
    impl Cells for Cells2 {
        fn count(&self) -> usize {
            2
        }
        fn cell(&self, index: usize) -> Cell {
            self.0[index]
        }
    }
    let cell = |max, curve| Cell {
        kind: CellKind::Number { min: 0, max },
        value: 0,
        curve,
    };
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let pushes = sink.0.len();
    let bad = Cells2([
        cell(16, TurnCurve::per_count()),
        cell(15, TurnCurve::placeholder()),
    ]);
    assert_eq!(
        focus.add_cells(CellPage::new(), &bad, &mut sink),
        Err(FocusError::BadCell(1))
    );
    assert!(focus.is_empty());
    assert_eq!(sink.0.len(), pushes, "a refused declaration pushes nothing");
    // the same cells with a range of whole words are fine, and a cells component cannot be added without its cells
    let good = Cells2([
        cell(16, TurnCurve::per_count()),
        cell(256 * 16, TurnCurve::placeholder()),
    ]);
    assert!(focus.add_cells(CellPage::new(), &good, &mut sink).is_ok());
    assert_eq!(
        focus.add(Component::Cells(CellPage::new()), &mut sink),
        Err(FocusError::NoComponent)
    );
    assert_eq!(focus.len(), 1);
}

/// Two lists; the first took the press of YES, then the focus moved to the second.
fn held_by_the_first() -> (Focus, Sink, ComponentId, ComponentId) {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let a = focus.add(list(), &mut sink).unwrap();
    let b = focus.add(list(), &mut sink).unwrap();
    assert_eq!(
        route(&mut focus, &press(Control::Yes)),
        RouteResult::HandledBy(a, ComponentAction::List(ListAction::Consumed))
    );
    focus.set(b, &mut sink).unwrap();
    (focus, sink, a, b)
}

#[test]
fn a_release_goes_to_the_component_that_took_the_press_even_if_the_focus_moved() {
    let (mut focus, _, a, _) = held_by_the_first();
    assert_eq!(
        route(&mut focus, &tap(Control::Yes)),
        RouteResult::HandledBy(a, ComponentAction::List(ListAction::Picked(0)))
    );
}

#[test]
fn a_release_is_routed_once() {
    let (mut focus, _, _, _) = held_by_the_first();
    route(&mut focus, &tap(Control::Yes));
    assert_eq!(
        route(&mut focus, &tap(Control::Yes)),
        RouteResult::Unhandled
    );
}

#[test]
fn a_release_whose_press_nobody_took_is_unhandled_whoever_has_the_focus() {
    let mut focus = single(list());
    assert_eq!(
        route(&mut focus, &tap(Control::Yes)),
        RouteResult::Unhandled
    );
    // a press nobody took (TRIG is not the list's) leaves nothing to release
    route(&mut focus, &press(Control::Trig(1)));
    assert_eq!(
        route(&mut focus, &release(Control::Trig(1))),
        RouteResult::Unhandled
    );
}

#[test]
fn a_release_the_behaviour_does_not_act_on_is_consumed_by_its_component_and_the_key_is_free_after()
{
    let (mut focus, _, a, _) = held_by_the_first();
    // synthesized: no TAP
    assert_eq!(
        route(&mut focus, &release(Control::Yes)),
        RouteResult::HandledBy(a, ComponentAction::List(ListAction::Consumed))
    );
    assert_eq!(
        route(&mut focus, &release(Control::Yes)),
        RouteResult::Unhandled
    );
}

#[test]
fn a_new_press_takes_over_a_lost_release() {
    let (mut focus, _, _, b) = held_by_the_first();
    assert_eq!(
        route(&mut focus, &press(Control::Yes)),
        RouteResult::HandledBy(b, ComponentAction::List(ListAction::Consumed))
    );
    assert!(matches!(
        route(&mut focus, &tap(Control::Yes)),
        RouteResult::HandledBy(id, _) if id == b
    ));
}

#[test]
fn a_turn_goes_to_the_focused_component_with_no_press() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    focus.add(list(), &mut sink).unwrap();
    let b = focus.add(list(), &mut sink).unwrap();
    focus.set(b, &mut sink).unwrap();
    assert!(matches!(
        focus.route(
            0,
            &ControlEvent::turn(Control::Level, 12, false, false),
            0,
            &Sources::none().with_rows(&Five)
        ),
        RouteResult::HandledBy(id, _) if id == b
    ));
}

#[test]
fn a_text_field_serves_one_component_only() {
    use crate::TextField;
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let id = focus
        .add_text(TextField::new(b"AB", false), &mut sink)
        .unwrap();
    let again = *focus.get(id).unwrap();
    let before = focus;
    assert_eq!(focus.add(again, &mut sink), Err(FocusError::TextInUse));
    assert_eq!(focus, before);
}

#[test]
fn a_focus_of_254_places_is_the_most_the_held_byte_can_name() {
    let mut sink = Sink::default();
    let mut focus = Focus::<254, 1>::new(&mut sink);
    for _ in 0..254 {
        focus.add(list(), &mut sink).unwrap();
    }
    focus.set(ComponentId(253), &mut sink).unwrap();
    focus.route(
        0,
        &press(Control::Down),
        0,
        &Sources::none().with_rows(&Five),
    );
    assert_eq!(focus.focused().map(|id| id.index()), Some(253));
}

/// Rows 0 and 3 are group headers.
struct Grouped;

impl Rows for Grouped {
    fn count(&self) -> usize {
        6
    }

    fn selectable(&self, row: usize) -> bool {
        row != 0 && row != 3
    }
}

#[test]
fn a_list_reads_its_rows_on_every_event_and_never_rests_on_a_header() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 1>::new(&mut sink);
    let id = focus.add(list(), &mut sink).unwrap();
    let sources = Sources::none().with_rows(&Grouped);
    // the cursor starts on the header 0: the first event settles it on row 1, then moves to 2
    focus.route(0, &press(Control::Down), 0, &sources);
    assert!(matches!(focus.get(id), Some(Component::List(l)) if l.selected() == 2));
    // 3 is a header: the move lands on 4
    focus.route(0, &press(Control::Down), 0, &sources);
    assert!(matches!(focus.get(id), Some(Component::List(l)) if l.selected() == 4));
    // the rows shrink to the one: the cursor follows the rows, with no call but the event
    assert_eq!(
        focus.route(
            0,
            &press(Control::Yes),
            0,
            &Sources::none().with_rows(&Five)
        ),
        RouteResult::HandledBy(id, ComponentAction::List(ListAction::Consumed))
    );
}

#[test]
fn a_scroll_view_and_a_panel_are_components_with_their_own_chords() {
    let mut sink = Sink::default();
    let mut focus = Focus::<4, 0>::new(&mut sink);
    let scroll = focus
        .add(Component::Scroll(ScrollView::new()), &mut sink)
        .unwrap();
    assert_eq!(focus.focused_chords(), ScrollView::CHORDS);
    if let Some(Component::Scroll(view)) = focus.get_mut(scroll) {
        view.set_content(10, 4);
    }
    assert!(matches!(
        route0(&mut focus, &press(Control::Down)),
        RouteResult::HandledBy(_, ComponentAction::Scroll(ScrollAction::Moved))
    ));
    let panel = focus
        .add(Component::Panel(SidePanel::new(PanelSide::Left)), &mut sink)
        .unwrap();
    focus.set(panel, &mut sink).unwrap();
    assert_eq!(focus.focused_chords(), SidePanel::CHORDS);
    assert!(matches!(
        route0(&mut focus, &press(Control::Right)),
        RouteResult::HandledBy(_, ComponentAction::Panel(PanelAction::Leave))
    ));
}

fn route0<const N: usize, const T: usize>(
    focus: &mut Focus<N, T>,
    event: &ControlEvent,
) -> RouteResult {
    focus.route(0, event, 0, &Sources::none())
}
