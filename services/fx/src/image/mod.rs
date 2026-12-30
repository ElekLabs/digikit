//! The device facts, the constants of the table the hooks read and the statics the assembler of the hooks names: the sizes of the effect pages, the limits of the send cells, the word map and the bound table of the effect pages.
pub use dkrt_sdk::records::{KIND_EFFECT, LEN_EFFECT, SERVICE_EFFECT};
mod bound_table;
mod bound_table_words;
mod counts;
mod device_facts;
mod effect_table;
mod hook_statics;
mod live_kit;
pub(crate) mod page_sizes;
pub mod send_layout;
mod send_table;
mod word;
#[rustfmt::skip]
mod gen_device_facts;
pub use bound_table::*;
pub(crate) use bound_table_words::w;
pub use counts::*;
pub use device_facts::*;
pub use effect_table::*;
pub use hook_statics::*;
pub(crate) use live_kit::*;
pub(crate) use page_sizes::*;
pub use send_table::slots;
pub(crate) use send_table::{page_cells, send_info, tracks};
pub use word::*;
