//! The model of the DIGIKIT MODULES list (docs: menu redesign, step 2). One owner, [`ModuleList`], holds the entries it was given, the category filter,
//! the sort key, the cursor and the visible index map; the menu draws from its queries and changes it through its verbs. Pure and allocation-free:
//! the menu maps its scan entries to [`ModuleEntry`] and calls [`ModuleList::rebuild`].
#![no_std]

mod category;
mod entry;
mod module_list;
mod sort;

pub use category::{Category, CategorySet, FilterLabel};
pub use entry::{ModuleEntry, Pending};
pub use module_list::{ModuleList, MAX_ENTRIES};
pub use sort::SortKey;
