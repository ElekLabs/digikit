//! The device facts, the constants of the table the hooks read and the statics the assembler of the hooks names: the sizes of the effect pages, the limits of the send cells, the word map and the bound table of the effect pages.
pub use dkrt_sdk::records::{KIND_EFFECT, LEN_EFFECT, SERVICE_EFFECT};
mod aligned16;
mod counts;
mod effect_table;
mod facts;
pub mod layout;
mod live_kit;
pub mod send_layout;
mod send_table;
mod symbols;
mod table;
#[rustfmt::skip]
mod tables;
pub mod words;
pub use aligned16::*;
pub use counts::*;
pub use effect_table::*;
pub use facts::*;
pub(crate) use layout::*;
pub(crate) use live_kit::*;
pub use send_table::slots;
pub(crate) use send_table::{page_cells, send_info, tracks};
pub use symbols::*;
pub use table::*;
pub(crate) use words::w;
