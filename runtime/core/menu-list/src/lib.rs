//! The models of the DIGIKIT menu's lists: the MODULES list (below) and the SHORTCUTS page ([`shortcuts`]).
//! The model of the DIGIKIT MODULES list (docs: menu redesign, step 2). One owner, [`ModuleList`], holds the entries it was given, the category filter,
//! the sort key and the visible index map; the menu draws from its queries and changes it through its verbs. It is the view model: it holds no cursor, its verbs take the cursor's row and return the same module's new row; [`Browser`] pairs it with the cursor for the view. Pure and allocation-free:
//! the menu maps its scan entries to [`ModuleEntry`] and calls [`ModuleList::rebuild`].
#![no_std]

mod about;
mod actions;
mod apply_run;
mod browser;
mod browser_action;
pub mod capi;
mod category;
mod entry;
mod health;
pub mod info;
mod info_page;
mod memory;
mod menu_rows;
mod module_list;
mod page;
mod panel;
mod root;
mod row;
mod row_text;
mod selection;
pub mod shortcuts;
mod sort;
mod status;
mod text_page;
mod text_slot;

pub use about::AboutFacts;
pub use apply_run::{ApplyRun, ApplyStep, Busy, Jobs, Plan, BUSY_PASSES, PATH_LEN};
pub use browser::Browser;
pub use browser_action::BrowserAction;
pub use category::{Category, CategorySet, FilterLabel};
pub use entry::{Mismatch, ModuleEntry, Pending};
pub use info::{Fit, InfoFacts};
#[cfg(any(test, feature = "fake"))]
pub use menu_rows::fake;
pub use menu_rows::{MenuRowKey, MenuRows, NoMenuRows};
pub use module_list::{ModuleList, MAX_ENTRIES};
pub use page::{Page, PageAnswer, PageKind};
pub use root::{RootAction, RootList, TEXT_BYTES as ROOT_TEXT_BYTES};
pub use row::Row;
pub use row_text::{RowText, TextOut};
pub use selection::{Leave, SavedList, Scan, Selection, Toggle};
pub use sort::SortKey;
pub use status::Status;
pub use text_page::{TextPage, TextStep};
pub use text_slot::TextSlot;
