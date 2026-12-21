//! FX ROUTING: the SETTINGS list of the effects with a page, the popup of the routes one may take, and what a pick does.
mod glue;
mod menu_text;
mod route_menu;
#[cfg(test)]
mod tests;
pub(crate) use glue::{apply, attach, poll};
pub use menu_text::*;
pub use route_menu::*;
