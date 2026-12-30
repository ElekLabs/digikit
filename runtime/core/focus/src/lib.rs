//! The C glue of `dk_focus` (`sdk/include/dk/ui/controls/focus.h`): the [`dkcontrols::Focus`] behind the `dk_focus_*` imports that the system package serves.
//!
//! A module owns the state ([`FocusState`], the C `dk_focus`) and the cells it shows; the behaviour is the Rust one, linked once into the package. Every verb takes the state and a
//! [`Host`] (the block clock, the device, the log of a refusal), so the decisions are plain code that host tests run over a fake host. [`c_api!`] defines the `extern "C"` functions
//! over one host; the package invokes it with the resident host, the host test with a fake one.
//!
//! The chords of the focused component go to the view pool of core/ui on every change of the focus ([`Host::set_view_chords`]); a push the pool refuses is logged and changes nothing else.
//!
//! A refused call (null pointer, a state that `dk_focus_init` did not write, a bad argument, a cell whose range cannot fit its feel) is logged through [`Host::refused`] and changes nothing.
#![cfg_attr(not(test), no_std)]

mod c_api;
mod cells;
mod chord_push;
mod focus_move;
mod host;
mod list;
mod panel;
mod route;
mod scroll;
mod state;
mod verbs;

pub use cells::{CCell, CCells};
pub use focus_move::{focused, set_focus};
pub use host::Host;
pub use list::{add_list, list_select, list_selected, list_shown, list_top, CBrowserView};
pub use panel::{add_panel, panel_selected, panel_show, panel_shown, panel_top};
pub use route::{CEvent, CRoute, Sources as CSources};
pub use scroll::{add_scroll, scroll_set, scroll_to_top, scroll_top};
pub use state::FocusState;
pub use verbs::{add_cells, cells_page, cells_pages, init, peeked_cell, route};
