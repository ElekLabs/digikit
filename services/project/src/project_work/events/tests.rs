use super::*;
use std::vec::Vec;

/// A queue that is full with a load first and clears and pastes, which do not merge, behind it.
fn full_with_a_load_first() -> Events {
    let mut events = Events::new();
    assert!(events.push_back(Event::Load(7)).is_none());
    for at in 0..EVENTS_MAX as u32 - 1 {
        let set = SlotSet::one(at);
        let event = if at % 2 == 0 {
            Event::Clear(set)
        } else {
            Event::Paste(set)
        };
        assert!(events.push_back(event).is_none());
    }
    events
}

fn slots(events: &mut Events) -> Vec<u32> {
    let mut out = Vec::new();
    while let Some(event) = events.front() {
        out.push(event.slot());
        events.pop_front();
    }
    out
}

#[test]
fn a_full_queue_drops_its_oldest_event_that_is_no_load() {
    let mut events = full_with_a_load_first();
    let lost = events.push_back(Event::Paste(SlotSet::one(20)));
    assert_eq!(lost.map(|event| event.slot()), Some(0));
    assert_eq!(slots(&mut events), [7, 1, 2, 3, 4, 20]);
}

#[test]
fn a_put_back_into_a_full_queue_drops_its_newest_event_that_is_no_load() {
    let mut events = Events::new();
    for at in 0..EVENTS_MAX as u32 - 1 {
        let set = SlotSet::one(at);
        let event = if at % 2 == 0 {
            Event::Clear(set)
        } else {
            Event::Paste(set)
        };
        events.push_back(event);
    }
    events.push_back(Event::Load(7));
    let lost = events.push_front(Event::Paste(SlotSet::one(20)));
    assert_eq!(lost.map(|event| event.slot()), Some(4));
    assert_eq!(slots(&mut events), [20, 0, 1, 2, 3, 7]);
}
