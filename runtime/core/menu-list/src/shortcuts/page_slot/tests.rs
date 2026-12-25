extern crate std;

use super::PageSlot;
use crate::shortcuts::capi::answer_result;
use crate::shortcuts::fake::{chord, Call, FakeSource};
use crate::shortcuts::ShortcutsPage;
use dkcontrols::{Control, ControlEvent, EventFlags};
use dkrt_sdk::keys;
use std::boxed::Box;

type Page = ShortcutsPage<FakeSource>;

fn yes_tap(page: &mut Page) {
    let flags = |bits| EventFlags::from_bits(bits);
    page.input(0, &ControlEvent::key(Control::Yes, flags(EventFlags::DOWN)));
    page.input(0, &ControlEvent::key(Control::Yes, flags(EventFlags::TAP)));
}

/// A page that captured a stock combination on its first action and waits for the answer.
fn asked() -> Box<Page> {
    let mut page = Box::new(Page::new(FakeSource::sample().without_project()));
    yes_tap(&mut page); // opens the module
    yes_tap(&mut page); // records the action
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::SRC));
    page.poll();
    page
}

fn rebinds(page: &Page) -> usize {
    page.source()
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Rebind(..)))
        .count()
}

#[test]
fn the_answer_reaches_the_page_that_asked() {
    let mut page = asked();
    let mut slot = PageSlot::new();
    unsafe { slot.open(&mut *page) };
    assert!(slot.answer(slot.opening(), answer_result::YES));
    assert_eq!(rebinds(&page), 1);
}

#[test]
fn a_late_answer_for_a_closed_page_does_nothing() {
    let mut first = asked();
    let mut slot = PageSlot::new();
    unsafe { slot.open(&mut *first) };
    let asked_in = slot.opening();
    slot.close(&*first);
    assert!(
        !slot.answer(asked_in, answer_result::YES),
        "no page is open"
    );

    // another page, waiting for its own answer, is not the one that asked
    let mut second = asked();
    unsafe { slot.open(&mut *second) };
    assert!(!slot.answer(asked_in, answer_result::YES));
    assert_eq!(rebinds(&first) + rebinds(&second), 0);
    assert!(slot.answer(slot.opening(), answer_result::NO));
}
