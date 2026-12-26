//! The voice-row steps of the DSP loader, as `Voices` methods by behaviour (check, make room, claim and publication words, lookups, placeholders), and what needs no
//! row: the DSP's voice registry (`CoreApi::info`, `dyndsp`), the section check and whether the loader is idle.

mod admit;
mod check;
mod claim;
mod lookup;
mod placeholder;

pub(crate) use check::check_sections;
pub use lookup::dyndsp;
pub(crate) use placeholder::loader_idle;
