use super::*;
use crate::{
    CellPage, ComponentAction, Control, DialogAction, DialogResult, DialogStep, EventFlags,
    ListAction, ListCursor, NoCells, SidePanel, TurnCurve,
};

fn tap(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::TAP))
}

fn press(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::DOWN))
}

fn list() -> Component {
    Component::List(ListCursor::new(5, 3, 16, TurnCurve::placeholder()))
}

fn route(focus: &mut Focus, event: &ControlEvent) -> RouteResult {
    focus.route(event, 0, &NoCells)
}

#[test]
fn the_focused_component_takes_what_its_behaviour_handles() {
    let mut focus = Focus::single(list());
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
    let mut focus = Focus::single(list());
    let before = focus;
    assert_eq!(
        route(&mut focus, &press(Control::Trig(3))),
        RouteResult::Unhandled
    );
    assert_eq!(focus, before);
}

#[test]
fn a_swallowing_dialog_is_handled_so_the_chain_stops_there() {
    let mut focus = Focus::single(Component::Dialog(DialogResult::confirm(false)));
    let id = focus.focused().unwrap();
    assert_eq!(
        route(&mut focus, &press(Control::Up)),
        RouteResult::HandledBy(id, ComponentAction::Dialog(DialogAction::Swallowed))
    );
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
    let mut focus = Focus::new();
    let a = focus.add(list()).unwrap();
    let b = focus.add(list()).unwrap();
    route(&mut focus, &press(Control::Down));
    assert!(matches!(focus.get(a), Some(Component::List(l)) if l.selected() == 1));
    assert!(matches!(focus.get(b), Some(Component::List(l)) if l.selected() == 0));
    focus.set(b).unwrap();
    route(&mut focus, &press(Control::Down));
    assert!(matches!(focus.get(b), Some(Component::List(l)) if l.selected() == 1));
}

#[test]
fn the_first_added_has_the_focus_and_next_and_previous_wrap() {
    let mut focus = Focus::new();
    assert_eq!(focus.focused(), None);
    let a = focus.add(list()).unwrap();
    let b = focus
        .add(Component::Panel(SidePanel::new(true, true)))
        .unwrap();
    let c = focus.add(list()).unwrap();
    assert_eq!(focus.focused(), Some(a));
    assert_eq!(focus.focus_next(), Ok(b));
    assert_eq!(focus.focus_next(), Ok(c));
    assert_eq!(focus.focus_next(), Ok(a));
    assert_eq!(focus.focus_previous(), Ok(c));
}

#[test]
fn an_empty_focus_routes_nothing_and_refuses_moves() {
    let mut focus = Focus::new();
    assert_eq!(
        route(&mut focus, &press(Control::Down)),
        RouteResult::Unhandled
    );
    assert_eq!(focus.focus_next(), Err(FocusError::NoComponent));
    assert_eq!(focus.focus_previous(), Err(FocusError::NoComponent));
    assert!(focus.focused_chords().is_empty());
}

#[test]
fn set_to_a_missing_component_fails_and_keeps_the_focus() {
    let mut focus = Focus::single(list());
    let other = focus.add(list()).unwrap();
    focus.set(other).unwrap();
    assert_eq!(focus.set(ComponentId(5)), Err(FocusError::NoComponent));
    assert_eq!(focus.focused(), Some(other));
}

#[test]
fn chords_follow_the_focus() {
    let mut focus = Focus::new();
    focus.add(list()).unwrap();
    focus
        .add(Component::Dialog(DialogResult::confirm(false)))
        .unwrap();
    assert_eq!(focus.focused_chords(), ListCursor::CHORDS);
    focus.focus_next().unwrap();
    assert_eq!(focus.focused_chords(), DialogResult::CONFIRM_CHORDS);
}

#[test]
fn a_choice_dialog_reports_the_chords_of_its_direction() {
    let vertical = Focus::single(Component::Dialog(DialogResult::choice(3, true)));
    let horizontal = Focus::single(Component::Dialog(DialogResult::choice(3, false)));
    assert_eq!(
        vertical.focused_chords(),
        DialogResult::VERTICAL_CHOICE_CHORDS
    );
    assert_eq!(
        horizontal.focused_chords(),
        DialogResult::HORIZONTAL_CHOICE_CHORDS
    );
}

#[test]
fn a_full_focus_refuses_loudly_and_keeps_what_it_has() {
    let mut focus = Focus::new();
    for _ in 0..FOCUS_CAPACITY {
        focus.add(list()).unwrap();
    }
    let before = focus;
    assert_eq!(focus.add(list()), Err(FocusError::Full));
    assert_eq!(focus, before);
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
                curve: TurnCurve::detent(),
            }
        }
    }
    let mut focus = Focus::new();
    let page = focus.add(Component::Cells(CellPage::new())).unwrap();
    focus.add(list()).unwrap();
    for _ in 0..8 {
        focus.route(
            &ControlEvent::turn(Control::Data(0), 1, false, false),
            0,
            &One,
        );
        focus.route(
            &ControlEvent::turn(Control::Data(0), -1, false, false),
            0,
            &One,
        );
    }
    assert!(matches!(focus.get(page), Some(Component::Cells(c)) if c.peeked() == Some(0)));
    focus.focus_next().unwrap();
    focus.tick(crate::VALUE_PEEK_MS);
    assert!(matches!(focus.get(page), Some(Component::Cells(c)) if c.peeked().is_none()));
}

#[test]
fn a_single_cell_page_is_two_lines() {
    let mut focus = Focus::single(Component::Cells(CellPage::new()));
    assert_eq!(
        route(&mut focus, &tap(Control::Yes)),
        RouteResult::Unhandled
    );
}
