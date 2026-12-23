//! The loads and saves the hooks recorded, in the order they happened. UI task only.
use super::save_fact::SaveFact;

/// One thing that happened to the current project.
#[derive(Clone, Copy)]
#[repr(u8)] // an explicit tag, so that `Empty` is all zero (the service is a bss static)
pub enum Event {
    Empty,
    /// The stock setter was called with this slot (a value past 127 leaves the project).
    Load(u32),
    /// A stock save ended well.
    Save(SaveFact),
}

impl Event {
    fn same_kind(&self, other: &Event) -> bool {
        matches!(
            (self, other),
            (Event::Load(_), Event::Load(_)) | (Event::Save(_), Event::Save(_))
        )
    }
}

/// How many events wait at most. Two of the same kind in a row are one (the later replaces the earlier), so only alternating loads and saves fill it.
pub const EVENTS_MAX: usize = 6;

/// The events in the order they arrived: a save goes before a load that came after it, so the image it freezes is that of the project that was current at the save. When it is full the
/// oldest event is dropped.
pub struct Events {
    items: [Event; EVENTS_MAX],
    len: usize,
}

impl Events {
    pub const fn new() -> Events {
        Events {
            items: [Event::Empty; EVENTS_MAX],
            len: 0,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn front(&self) -> Option<Event> {
        (self.len > 0).then(|| self.items[0])
    }
    /// The event after the first.
    pub fn second(&self) -> Option<Event> {
        (self.len > 1).then(|| self.items[1])
    }
    pub fn has_load(&self) -> bool {
        self.items[..self.len]
            .iter()
            .any(|event| matches!(event, Event::Load(_)))
    }
    pub fn pop_front(&mut self) {
        let mut at = 1;
        while at < self.len {
            self.items[at - 1] = self.items[at];
            at += 1;
        }
        self.len = self.len.saturating_sub(1);
    }
    /// An event that just happened: after all the others. A load right after a load, or a save right after a save, replaces it (nothing was frozen between them).
    pub fn push_back(&mut self, event: Event) {
        if self.len > 0 && self.items[self.len - 1].same_kind(&event) {
            self.items[self.len - 1] = event;
            return;
        }
        if self.len == EVENTS_MAX {
            self.pop_front();
        }
        self.items[self.len] = event;
        self.len += 1;
    }
    /// An event that was started and put back: first again, unless a newer one of its kind is first already.
    pub fn push_front(&mut self, event: Event) {
        if self.len > 0 && self.items[0].same_kind(&event) {
            return;
        }
        if self.len == EVENTS_MAX {
            self.len -= 1;
        }
        let mut at = self.len;
        while at > 0 {
            self.items[at] = self.items[at - 1];
            at -= 1;
        }
        self.items[0] = event;
        self.len += 1;
    }
}

impl SaveFact {
    /// Did the save record come from a stock save at `slot`?
    pub fn is_of(&self, slot: u32) -> bool {
        self.slot() == slot
    }
}
