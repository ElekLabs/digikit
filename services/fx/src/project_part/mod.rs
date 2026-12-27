//! fx's part of the project's `.dkp`: what both kinds of values that fx keeps there share. The knob values (`knobs`) and the send amounts (`sends`) are each a `Kept` over it.
//!
//! `PartPass` is the one owner of the UI-loop pass over the project (registration, reserve, what the project service and the stock loader told); `Kept` the values of one kind; the
//! format, the rules (`RowValues`), the window and the seam (`ProjectLink`) are below them.
#[cfg(test)]
mod fake_part;
mod identity;
mod kept;
mod kit_words;
mod kits_loaded;
mod notices;
mod part_bytes;
mod part_entry;
mod part_pass;
mod part_window;
mod project_kits;
mod project_link;
mod row_values;
mod stock_act;

pub(crate) use identity::{has_word, key_of, send_key_of, Identity};
pub(crate) use kept::{Arrival, Kept};
pub(crate) use kit_words::{KitWords, Words};
pub(crate) use notices::{short_name, NAME_MAX};
pub use notices::{Notice, Notices};
pub(crate) use part_pass::{register, News, PartPass};
pub(crate) use project_kits::ProjectKits;
#[cfg(target_arch = "m68k")]
pub use project_link::Real;
pub use project_link::{part_event, Absent, ProjectLink, BEFORE_FREEZE, INSTALLED};
pub(crate) use project_link::{ProjectWindow, TAG};
pub(crate) use row_values::RowValues;
