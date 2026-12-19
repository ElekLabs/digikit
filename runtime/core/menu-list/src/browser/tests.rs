extern crate std;

use crate::{Browser, Category, ModuleEntry};
use core::mem::MaybeUninit;
use dkcontrols::{Control, ControlEvent, EventFlags, ListAction};
use dkheader::category;
use std::vec::Vec;

fn entry(name: &'static str) -> ModuleEntry<'static> {
    ModuleEntry::new(name, name, Category::of(category::FX).unwrap())
}

fn browser(names: &[&'static str]) -> Browser {
    let mut slot = MaybeUninit::<Browser>::uninit();
    // SAFETY: init writes the whole slot.
    let mut b = unsafe {
        Browser::init(slot.as_mut_ptr());
        slot.assume_init()
    };
    let entries: Vec<_> = names.iter().map(|n| entry(n)).collect();
    b.rebuild(&entries);
    b
}

fn press(c: Control) -> ControlEvent {
    ControlEvent::key(c, EventFlags::from_bits(EventFlags::DOWN))
}

fn release(c: Control) -> ControlEvent {
    ControlEvent::key(c, EventFlags::from_bits(EventFlags::TAP))
}

fn turn(counts: i32) -> ControlEvent {
    ControlEvent::turn(Control::Level, counts, false, false)
}

#[test]
fn up_and_down_move_the_cursor_and_stop_at_the_ends() {
    let mut b = browser(&["a", "b", "c"]);
    assert_eq!(b.input(0, &press(Control::Up)), ListAction::Consumed);
    assert_eq!(b.cursor(), 0);
    assert_eq!(b.input(0, &press(Control::Down)), ListAction::Moved);
    assert_eq!(b.input(0, &press(Control::Down)), ListAction::Moved);
    assert_eq!(b.input(0, &press(Control::Down)), ListAction::Consumed);
    assert_eq!(b.cursor(), 2);
}

#[test]
fn a_repeat_of_a_held_key_moves_again() {
    let mut b = browser(&["a", "b", "c", "d"]);
    let repeat = ControlEvent::key(
        Control::Down,
        EventFlags::from_bits(EventFlags::DOWN | EventFlags::REPEAT),
    );
    b.input(0, &press(Control::Down));
    assert_eq!(b.input(0, &repeat), ListAction::Moved);
    assert_eq!(b.cursor(), 2);
    // the release of the press is the list's too, and moves nothing
    assert_eq!(b.input(0, &release(Control::Down)), ListAction::Consumed);
    assert_eq!(b.cursor(), 2);
}

#[test]
fn yes_picks_the_row_on_its_release_and_no_goes_back() {
    let mut b = browser(&["a", "b"]);
    b.input(0, &press(Control::Down));
    assert_eq!(b.input(0, &press(Control::Yes)), ListAction::Consumed);
    assert_eq!(b.input(0, &release(Control::Yes)), ListAction::Picked(1));
    assert_eq!(b.input(0, &release(Control::No)), ListAction::Back);
}

#[test]
fn an_empty_list_picks_nothing() {
    let mut b = browser(&[]);
    assert_eq!(b.input(0, &press(Control::Yes)), ListAction::Unhandled);
    assert_eq!(b.input(0, &release(Control::Yes)), ListAction::Unhandled);
}

#[test]
fn a_key_the_list_does_not_use_is_unhandled() {
    let mut b = browser(&["a"]);
    assert_eq!(b.input(0, &press(Control::Trig(3))), ListAction::Unhandled);
    assert_eq!(b.input(0, &press(Control::Other)), ListAction::Unhandled);
}

#[test]
fn the_level_encoder_turns_with_the_stock_feel() {
    // a knob at rest swallows its first counts (the dead zone), then a row is 6 counts
    let mut b = browser(&["a", "b", "c", "d", "e"]);
    assert_eq!(b.input(0, &turn(6)), ListAction::Consumed);
    assert_eq!(b.input(0, &turn(6)), ListAction::Consumed);
    assert_eq!(b.cursor(), 0);
    assert_eq!(b.input(0, &turn(6)), ListAction::Moved);
    assert_eq!(b.cursor(), 1);
}

#[test]
fn the_cursor_follows_its_module_when_the_entries_change() {
    let mut b = browser(&["b", "c", "d"]);
    b.input(0, &press(Control::Down)); // on c
    b.rebuild(&[entry("a"), entry("b"), entry("c"), entry("d")]);
    assert_eq!(b.cursor(), 2);
    assert_eq!(b.entry_index(b.cursor()), Some(2));
}

#[test]
fn the_cursor_is_clamped_when_its_module_leaves() {
    let mut b = browser(&["a", "b", "c"]);
    b.input(0, &press(Control::Down));
    b.input(0, &press(Control::Down));
    b.rebuild(&[entry("a")]);
    assert_eq!(b.cursor(), 0);
}

#[test]
fn an_empty_browser_keeps_the_cursor_at_zero() {
    let mut b = browser(&[]);
    b.input(0, &press(Control::Down));
    assert_eq!((b.cursor(), b.count(), b.entry_index(0)), (0, 0, None));
}
