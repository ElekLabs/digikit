//! The choices of the machines of the loaded modules: the words of a sound that the firmware must not smooth. A choice (a list, a picker) has no value between two of
//! its values, so the voice takes it whole. The firmware smooths every word of a track once a block; the machines service copies the choice words over the smoothed copy
//! right after it (finding 04, "The smoother").
mod rows;
mod rule;
mod words;

pub use rows::{MirrorRows, TrackType};
pub use rule::is_choice;
pub use words::{ChoiceTable, ChoiceWords, DKRT_CHOICE_WORDS};
