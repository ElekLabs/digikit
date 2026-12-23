extern crate std;
use super::*;
use crate::chord_walk::ROLES;
use crate::{CellPage, Control, DialogResult, EventFlags, PanelSide, Rows, SidePanel, TurnCurve};
use std::vec::Vec;

/// One component of each kind and variant, as a view declares them.
fn every_component() -> Vec<Component> {
    std::vec![
        Component::List(ListCursor::new(5, 3, 16, TurnCurve::placeholder())),
        Component::Dialog(DialogResult::confirm(false)),
        Component::Dialog(DialogResult::confirm(true)),
        Component::Dialog(DialogResult::choice(3, true)),
        Component::Dialog(DialogResult::choice(3, false)),
        Component::Text(TextSlot(0)),
        Component::Panel(SidePanel::new(PanelSide::Left)),
        Component::Panel(SidePanel::new(PanelSide::Right)),
        Component::Scroll(ScrollView::new()),
        Component::Toggle(TrackToggle::new(2)),
        Component::Cells(CellPage::new()),
        Component::Cells(CellPage::with_page_keys(2).unwrap()),
    ]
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

fn taken(component: &mut Component, event: &ControlEvent) -> bool {
    let mut texts = [Some(TextField::<FOCUS_TEXT>::new(b"A", true))];
    let sources = Sources::none().with_rows(&Five);
    component.route(0, event, 0, &sources, &mut texts).is_some()
}

/// The contract of a behaviour (`Chord`): a key it took on the press is taken on its repeats and its release too, with or without the tap bit, so no event of a key it started
/// reaches the page below as unhandled. A behaviour that leaves them unhandled is read as not owning the key (the view pool sends them on only by the holder table of `Focus`).
#[test]
fn every_behaviour_takes_the_repeats_and_the_release_of_a_key_it_took() {
    for role in ROLES.iter().copied().filter(|r| r.key_slot().is_some()) {
        for func in [0, EventFlags::FUNC] {
            let press = ControlEvent::key(role, EventFlags::from_bits(EventFlags::DOWN | func));
            let repeat = ControlEvent::key(
                role,
                EventFlags::from_bits(EventFlags::DOWN | EventFlags::REPEAT | func),
            );
            let tap = ControlEvent::key(role, EventFlags::from_bits(EventFlags::TAP | func));
            let release = ControlEvent::key(role, EventFlags::from_bits(func));
            for mut component in every_component() {
                if !taken(&mut component, &press) {
                    continue;
                }
                for follow in [repeat, tap, release] {
                    assert!(
                        taken(&mut component, &follow),
                        "{component:?} took {press:?} and leaves {follow:?} unhandled"
                    );
                }
            }
        }
    }
}

/// A list never changes its count without rows: an event for it with no rows source is not taken, and its count and selection stay as they were.
#[test]
fn a_list_without_rows_takes_no_event_and_keeps_its_state() {
    let mut cursor = ListCursor::new(5, 3, 16, TurnCurve::placeholder());
    cursor.select(3);
    let mut component = Component::List(cursor);
    let release = ControlEvent::key(Control::Down, EventFlags::from_bits(0));
    let press = ControlEvent::key(Control::Down, EventFlags::from_bits(EventFlags::DOWN));
    for event in [release, press] {
        assert!(component
            .route(0, &event, 0, &Sources::none(), &mut [])
            .is_none());
    }
    assert_eq!(component, Component::List(cursor));
}
