//! The loads, saves, clears and pastes the hooks recorded, in the order they happened. UI task only.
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
    /// The slot was cleared: its files go to the archive.
    Clear(u32),
    /// The slot was pasted over: its old files go to the archive and the source's file is copied to it.
    Paste(u32),
}

impl Event {
    /// The slot the event is for. (If-let chain, not a `match`: a match of this size compiles to a jump table, whose words the ColdFire ISA check of the packer reads as instructions.)
    pub fn slot(&self) -> u32 {
        if let Event::Load(slot) | Event::Clear(slot) | Event::Paste(slot) = *self {
            slot
        } else if let Event::Save(fact) = self {
            fact.slot()
        } else {
            0
        }
    }
    /// A load after a load replaces it; a save after a save of the same slot replaces it (nothing was frozen between them). A save of another slot is another event: both write. The same slot cleared or pasted twice in a row is done once.
    fn replaced_by(&self, newer: &Event) -> bool {
        if let (Event::Load(_), Event::Load(_)) = (self, newer) {
            true
        } else if let (Event::Save(old), Event::Save(new)) = (self, newer) {
            old.is_of(new.slot())
        } else if let (Event::Clear(old), Event::Clear(new)) = (self, newer) {
            old == new
        } else if let (Event::Paste(old), Event::Paste(new)) = (self, newer) {
            old == new
        } else {
            false
        }
    }
}

/// How many events wait at most. A load after a load and a save after a save of the same slot are one event, so only alternating loads and saves, or saves of other slots, fill it.
pub const EVENTS_MAX: usize = 6;

/// The events in the order they arrived (a clear or a paste is work like a save, and keeps its place among them): a save goes before a load that came after it, so the image it freezes is that of the project that was current at the save. When it is full the
/// oldest event is dropped and given back, so that the caller says so.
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
    /// An event that just happened: after all the others, or in place of the last when that is replaced by it. When the queue is full the oldest event is dropped and returned.
    pub fn push_back(&mut self, event: Event) -> Option<Event> {
        if self.len > 0 && self.items[self.len - 1].replaced_by(&event) {
            self.items[self.len - 1] = event;
            return None;
        }
        let mut dropped = None;
        if self.len == EVENTS_MAX {
            dropped = self.front();
            self.pop_front();
        }
        self.items[self.len] = event;
        self.len += 1;
        dropped
    }
    /// An event that was started and put back: first again, unless a newer one that replaces it is first already. When the queue is full the newest event is dropped and returned.
    pub fn push_front(&mut self, event: Event) -> Option<Event> {
        if self.len > 0 && event.replaced_by(&self.items[0]) {
            return None;
        }
        let mut dropped = None;
        if self.len == EVENTS_MAX {
            self.len -= 1;
            dropped = Some(self.items[self.len]);
        }
        let mut at = self.len;
        while at > 0 {
            self.items[at] = self.items[at - 1];
            at -= 1;
        }
        self.items[0] = event;
        self.len += 1;
        dropped
    }
}
