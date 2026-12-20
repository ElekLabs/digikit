//! How key events become binding calls: the classification of a firmware key event (`key_flags`), the held keys (`key_state`), the chord a press completes (`chord_matcher`) and what may fire at that press (`precedence`).
mod chord_matcher;
mod key_flags;
mod key_state;
mod precedence;
pub use chord_matcher::{ChordMatcher, Fire, Fires, Verdict};
pub use key_flags::KeyFlags;
pub use key_state::KeyState;
pub use precedence::{Precedence, Tier};
