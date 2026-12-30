//! [`Nrpn`]: the NRPN of each channel, put together as the firmware does it: control change 99 and 98 name the number, in any order, and each of them clears the
//! data; then 6 (data) and 38 (fine data) each give a value, with the other part as it is. A number with 127 in a half is none. There is no time-out. The firmware
//! does not use 96 and 97, and neither does this.
use super::Value;
use core::sync::atomic::{AtomicU8, Ordering};

const NUMBER_HIGH: u8 = 99;
const NUMBER_LOW: u8 = 98;
const DATA: u8 = 6;
const DATA_FINE: u8 = 38;

/// Whether control change `number` is a part of an NRPN: it is then no control of its own.
pub(super) fn is_part(number: u8) -> bool {
    matches!(number, DATA | DATA_FINE | 96..=NUMBER_HIGH)
}

pub(super) fn is_number(number: u16) -> bool {
    number < 0x3f80 && number & 0x7f != 0x7f
}

/// Each half of the number is kept with all 7 bits turned over, so that zero bytes are "no number".
#[derive(Default)]
struct Channel {
    high: AtomicU8,
    low: AtomicU8,
    data: AtomicU8,
    fine: AtomicU8,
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
                    high: AtomicU8::new(0),
                    low: AtomicU8::new(0),
                    data: AtomicU8::new(0),
                    fine: AtomicU8::new(0),
                }
            }; 16],
        }
    }

    /// A part of an NRPN on `channel`; the number and the value when it was data for a number.
    pub(super) fn read(&self, channel: u8, part: u8, byte: u8) -> Option<(u16, Value)> {
        let c = &self.channels[usize::from(channel & 0xf)];
        let set = |to: &AtomicU8, byte: u8| to.store(byte, Ordering::Relaxed);
        let get = |from: &AtomicU8| u16::from(from.load(Ordering::Relaxed));
        match part {
            NUMBER_HIGH | NUMBER_LOW => {
                set(
                    if part == NUMBER_HIGH { &c.high } else { &c.low },
                    byte ^ 0x7f,
                );
                set(&c.data, 0);
                set(&c.fine, 0);
                return None;
            }
            DATA => set(&c.data, byte),
            DATA_FINE => set(&c.fine, byte),
            _ => return None,
        }
        let number = (get(&c.high) ^ 0x7f) << 7 | (get(&c.low) ^ 0x7f);
        is_number(number).then(|| (number, Value::Fine(get(&c.data) << 7 | get(&c.fine))))
    }
}
