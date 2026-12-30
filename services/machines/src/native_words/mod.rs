//! The two words of a track's sound that the stock firmware splits the sample number into, offered as two more native places of a machine's parameters on the device
//! that has them (finding 250). A word there is saved, locked, moved by an LFO and copied by the firmware itself, with no knob position of its own.
mod places;
mod record_slot;
mod table;

pub use places::{Place, Places};
pub use record_slot::NativeSlot;
pub use table::{NativeTable, NativeWords, DKRT_NATIVE_WORDS, FIRST_WORD, WORDS};
