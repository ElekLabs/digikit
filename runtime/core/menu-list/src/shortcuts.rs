//! The model of DIGIKIT > SHORTCUTS: a menu of the modules that have actions and, inside a module, its actions with their keys and marks, and the keys to record, cancel and reset. [`ShortcutsPage`] is the one owner of the
//! page's state (the level, the list of each level and what the page is doing); the data and the effects come from the [`BindingSource`] passed in. Pure and allocation-free.

mod binding_source;
mod key_text;
mod level;
mod level_list;
mod marks;
mod modules;
mod page;
mod page_action;
mod page_slot;
mod resident_link;
mod row_view;
mod service_bindings;

pub mod capi;
#[cfg(any(test, feature = "fake"))]
pub mod fake;

pub use binding_source::{
    ActionId, ActionRow, BindingSource, Captured, Chord, ModuleKey, Refused, SaveRefusal, Scope,
    WrittenStores,
};
pub use key_text::KeyText;
pub use level::Level;
pub use marks::{Mark, Marks};
pub use modules::{module_count, module_of, module_span};
pub use page::ShortcutsPage;
pub use page_action::PageAction;
pub use page_slot::PageSlot;
pub use resident_link::{LinkError, ResidentLink, MODULE_NAME_BYTES};
pub use row_view::{Note, RowView};
pub use service_bindings::ServiceBindings;
