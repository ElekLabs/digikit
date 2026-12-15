//! How key events become binding calls: the classification of a firmware key event (`key_flags`), the held keys (`key_state`) and the chord a press completes (`chord_matcher`).
mod chord_matcher;
mod key_flags;
mod key_state;
pub use chord_matcher::{ChordMatcher, Fire, Fires, Verdict};
pub use key_flags::KeyFlags;
pub use key_state::KeyState;
