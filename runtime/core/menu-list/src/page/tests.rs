use super::*;
use dkcontrols::{Control, EventFlags};

fn tap(p: &mut Page, control: Control) -> PageAnswer {
    let press = ControlEvent::key(control, EventFlags::from_bits(EventFlags::DOWN));
    let first = p.input(0, &press);
    let release = ControlEvent::key(control, EventFlags::from_bits(EventFlags::TAP));
    let second = p.input(0, &release);
    if first == PageAnswer::Consumed {
        second
    } else {
        first
    }
}

#[test]
fn a_menu_picks_the_row_under_its_cursor_and_stops_at_the_ends() {
    let mut p = Page::new(PageKind::Menu);
    p.set_rows(4, 5);
    tap(&mut p, Control::Up);
    assert_eq!(p.cursor(), 0);
    for _ in 0..5 {
        tap(&mut p, Control::Down);
    }
    assert_eq!(p.cursor(), 3);
    assert_eq!(tap(&mut p, Control::Yes), PageAnswer::Picked(3));
    assert_eq!(tap(&mut p, Control::No), PageAnswer::Back);
    assert_eq!(tap(&mut p, Control::Other), PageAnswer::Unhandled);
}

#[test]
fn a_scroll_page_moves_only_when_the_rows_do_not_fit_and_keeps_its_place() {
    let mut p = Page::new(PageKind::Scroll);
    p.set_rows(6, 7);
    tap(&mut p, Control::Down);
    assert_eq!(p.top(), 0);
    p.set_rows(10, 7);
    for _ in 0..9 {
        tap(&mut p, Control::Down);
    }
    assert_eq!(p.top(), 3);
    p.set_rows(10, 7);
    assert_eq!(p.top(), 3);
    assert_eq!(tap(&mut p, Control::No), PageAnswer::Back);
    assert_eq!(tap(&mut p, Control::Other), PageAnswer::Unhandled);
}
