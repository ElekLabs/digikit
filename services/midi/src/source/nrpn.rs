//! [`Nrpn`]: the parameter number that is chosen on each channel, and what its data says. Control change 99 and 98 name an NRPN, 101 and 100 an RPN, in any order;
//! each of the four chooses its kind, takes the other kind away and clears the data. Then 6 (data) and 38 (fine data) of an NRPN each give a value, with the other
//! part as it is. The data of an RPN is none of ours. A number with 127 in a half is none, and there is no time-out: with no number chosen, the data numbers are
//! control changes like the others. The firmware does not use 96 and 97, and neither does this.
use super::Value;
use core::sync::atomic::{AtomicU8, Ordering};

const RPN_HIGH: u8 = 101;
const NUMBER_HIGH: u8 = 99;
const NUMBER_LOW: u8 = 98;
const DATA: u8 = 6;
const DATA_FINE: u8 = 38;

/// Whether control change `number` chooses a parameter number: it is then no control of its own, and no mapping of it acts.
pub(super) fn is_selector(number: u8) -> bool {
    matches!(number, NUMBER_LOW..=RPN_HIGH)
}

/// Whether control change `number` is the data of the chosen number.
pub(super) fn is_data(number: u8) -> bool {
    matches!(number, DATA | DATA_FINE | 96 | 97)
}

pub(super) fn is_number(number: u16) -> bool {
    number < 0x3f80 && number & 0x7f != 0x7f
}

/// What a data byte is.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Data {
    /// The number of the chosen NRPN and its value now.
    Nrpn(u16, Value),
    /// A part of an RPN, or of an NRPN that gives no value.
    Other,
    /// No number is chosen: a control change of its own.
    Control,
}

/// One number. Each half is kept with all 7 bits turned over, so that zero bytes are "no number".
#[derive(Default)]
struct Number {
    high: AtomicU8,
    low: AtomicU8,
}

impl Number {
    const fn new() -> Number {
        Number {
            high: AtomicU8::new(0),
            low: AtomicU8::new(0),
        }
    }

    fn set(&self, high: bool, byte: u8) {
        let half = if high { &self.high } else { &self.low };
        half.store(byte ^ 0x7f, Ordering::Relaxed);
    }

    fn clear(&self) {
        self.high.store(0, Ordering::Relaxed);
        self.low.store(0, Ordering::Relaxed);
    }

    fn chosen(&self) -> Option<u16> {
        let get = |half: &AtomicU8| u16::from(half.load(Ordering::Relaxed) ^ 0x7f);
        let number = get(&self.high) << 7 | get(&self.low);
        is_number(number).then_some(number)
    }
}

#[derive(Default)]
struct Channel {
    nrpn: Number,
    rpn: Number,
    data: AtomicU8,
    fine: AtomicU8,
    /// The data of the chosen number is ours until another control change comes: LEARN took the number.
    kept: AtomicU8,
}

/// The MIDI task's alone.
#[derive(Default)]
pub struct Nrpn {
    channels: [Channel; 16],
}

impl Nrpn {
    pub const fn new() -> Nrpn {
        Nrpn {
            channels: [const {
                Channel {
                    nrpn: Number::new(),
                    rpn: Number::new(),
                    data: AtomicU8::new(0),
                    fine: AtomicU8::new(0),
                    kept: AtomicU8::new(0),
                }
            }; 16],
        }
    }

    fn channel(&self, channel: u8) -> &Channel {
        &self.channels[usize::from(channel & 0xf)]
    }

    /// A control change 98 to 101 ([`is_selector`]) on `channel`.
    pub(super) fn select(&self, channel: u8, part: u8, byte: u8) {
        let c = self.channel(channel);
        let (chosen, other) = match part {
            NUMBER_LOW | NUMBER_HIGH => (&c.nrpn, &c.rpn),
            _ => (&c.rpn, &c.nrpn),
        };
        chosen.set(part == NUMBER_HIGH || part == RPN_HIGH, byte);
        other.clear();
        c.data.store(0, Ordering::Relaxed);
        c.fine.store(0, Ordering::Relaxed);
        self.release(channel);
    }

    /// A data byte ([`is_data`]) on `channel`.
    pub(super) fn data(&self, channel: u8, part: u8, byte: u8) -> Data {
        let c = self.channel(channel);
        let Some(number) = c.nrpn.chosen() else {
            return match c.rpn.chosen() {
                Some(_) => Data::Other,
                None => Data::Control,
            };
        };
        match part {
            DATA => c.data.store(byte, Ordering::Relaxed),
            DATA_FINE => c.fine.store(byte, Ordering::Relaxed),
            _ => return Data::Other,
        }
        let get = |from: &AtomicU8| u16::from(from.load(Ordering::Relaxed));
        Data::Nrpn(number, Value::Fine(get(&c.data) << 7 | get(&c.fine)))
    }

    /// Keep the data of the number that is chosen on `channel`.
    pub(super) fn keep(&self, channel: u8) {
        self.channel(channel).kept.store(1, Ordering::Relaxed);
    }

    /// Another control change on `channel`: the data that was kept ends.
    pub(super) fn release(&self, channel: u8) {
        self.channel(channel).kept.store(0, Ordering::Relaxed);
    }

    pub(super) fn keeps(&self, channel: u8) -> bool {
        self.channel(channel).kept.load(Ordering::Relaxed) != 0
    }
}
