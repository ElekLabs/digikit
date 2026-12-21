//! The model of DIGIKIT > SHORTCUTS: the actions of every module grouped by module, with their keys and marks, and the keys to record, cancel and reset. [`ShortcutsPage`] is the one owner of the
//! page's state (the cursor of the stock list feel and what the page is doing); the data and the effects come from the [`BindingSource`] passed in. Pure and allocation-free.

mod binding_source;
mod key_text;
mod marks;
mod page;
mod page_action;
mod row_view;
mod rows;

pub mod capi;
#[cfg(any(test, feature = "fake"))]
pub mod fake;

pub use binding_source::{ActionId, ActionRow, BindingSource};
pub use key_text::KeyText;
pub use marks::{Mark, Marks};
pub use page::ShortcutsPage;
pub use page_action::PageAction;
pub use row_view::{Prompt, RowView};
pub use rows::{row_at, row_count, row_of, Row};
