//! Who receives a key's up.

use crate::subscriber_slot::SubscriberSlot;
use crate::view_cookie::ViewCookie;

const KIND_SHIFT: u32 = 24;
const PAYLOAD_MASK: u32 = 0x00ff_ffff;
const FIRMWARE: u32 = 1;
const SUBSCRIBER: u32 = 2;
const VIEW: u32 = 3;
const ORPHAN: u32 = 4;

/// The receiver of a key that is down. A key that is up has none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Receiver {
    /// The down went on to the stock walker.
    Firmware,
    /// The subscriber of this slot claimed the down.
    Subscriber(SubscriberSlot),
    /// The module view of this cookie took the down.
    View(ViewCookie),
    /// The receiver went away with the key still down.
    Orphan,
}

impl Receiver {
    /// The table's word of a receiver (published by the info table): the kind in the top byte and the payload below it. A key that is up is the word 0.
    pub const fn to_word(self) -> u32 {
        match self {
            Self::Firmware => FIRMWARE << KIND_SHIFT,
            Self::Subscriber(slot) => SUBSCRIBER << KIND_SHIFT | slot.index() as u32,
            Self::View(cookie) => VIEW << KIND_SHIFT | cookie.raw(),
            Self::Orphan => ORPHAN << KIND_SHIFT,
        }
    }

    /// The receiver a word of the table holds; `None` for 0 (the key is up).
    pub const fn from_word(word: u32) -> Option<Self> {
        let payload = word & PAYLOAD_MASK;
        match word >> KIND_SHIFT {
            FIRMWARE => Some(Self::Firmware),
            SUBSCRIBER => match SubscriberSlot::new(payload as usize) {
                Some(slot) => Some(Self::Subscriber(slot)),
                None => None,
            },
            VIEW => Some(Self::View(ViewCookie::from_raw(payload))),
            ORPHAN => Some(Self::Orphan),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
