//! How key events become binding calls: the classification of a firmware key event (`key_flags`), the held keys (`key_state`), the chord a press completes (`chord_matcher`), the next chord taken instead of fired (`capture`), the page it was started on (`chord_scope`), the keys of a module's mode (`key_mode`) and what may fire at that press (`precedence`).
mod capture;
mod chord_matcher;
mod chord_scope;
mod key_flags;
mod key_mode;
mod key_state;
mod precedence;
pub use capture::{Capture, CapturePhase, CaptureTarget};
pub use chord_matcher::{ChordMatcher, Fire, Fires, Verdict};
pub use chord_scope::ChordScope;
pub use key_flags::KeyFlags;
pub use key_mode::{KeyCall, KeyMode, ModeKey, ModePress, MODE_KEYS};
pub use key_state::KeyState;
pub use precedence::{Precedence, Tier};
