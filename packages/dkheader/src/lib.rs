//! The header table of a `.dks` or `.dkm`, and what a `.dkm` takes of the device. One `no_std` implementation of the format for the runtime, the DIGIKIT menu, patchkit and its wasm.
//!
//! [`PackageHeader`] is the checked view of the header table (docs/design/digikit-dkm.md): the table frames the items the file declares, and each item kind has its file
//! (`needs.rs`, `uses.rs`, `resources.rs`, `labels.rs`, `keys.rs`, `records.rs`, `hooks.rs`, `firmware.rs`) with its readers. [`Table`] and [`write_table`] write one. [`Needs`] and
//! [`needs_of`] infer what a load takes of the arena, the DSP area and the rows, from the file's own contents.
#![no_std]

mod bytes;
mod error;
mod firmware;
#[rustfmt::skip]
mod gen_limits;
mod hooks;
mod identity;
mod inferred_needs;
mod keys;
mod labels;
mod menu_row;
mod module_name;
mod name_hash;
mod needs;
mod package_header;
pub mod peer_voice;
mod record_tail;
mod records;
mod resources;
pub mod table;
#[cfg(test)]
mod table_fixtures;
mod table_write;
mod tail_recipe;
mod uses;

pub use bytes::Bytes;
pub use error::Error;
pub use firmware::*;
/// The loader's format limits, from `[limits.format]` of sdk/sdk.toml (`HEADER`, `DSP_HEADER`, `MAX_RELOCS`, `MAX_IMPORTS`,
/// `MAX_CF_IMPORTS`, `MAX_VOICE_ROWS`, `MAX_FX`, `MAX_STATE_VOICES`, `MAX_STATE_BYTES`, `GRANULE`, `DSP_SLACK`, `ARENA_HDR`).
pub use gen_limits::*;
pub use hooks::*;
pub use identity::{
    category_of, type_of, DisplayName, Identity, AUTHOR_BYTES, DISPLAY_NAME_BYTES, IDENTITY_BYTES,
};
pub use inferred_needs::{arena_block, listing_of, needs_of, HardNeeds, Listing, Needs};
pub use keys::{group_in, Group, GroupRef, KeyId, KeyList, GROUP_HEAD};
pub use labels::{Label, LABEL_BYTES};
pub use menu_row::{MENU_ROW_EXPORT, MENU_ROW_SYMBOL};
pub use module_name::{reserved_module_name, valid_module_name};
pub use name_hash::{name_hash, name_hash_bytes};
pub use needs::{Need, NEED_HARD, NEED_PLATFORM};
pub use package_header::PackageHeader;
pub use record_tail::{imports_ui, record_block_bytes, record_tail, RecordTail, UI_IMPORT};
pub use records::{KindDecl, Payload, MAX_PAYLOADS, PAYLOAD_BYTES};
pub use resources::{aggregate, limit_kind, limit_src, scale_src, Resource, RESOURCE_BYTES};
pub use table::{table_size, tag, HeaderError, Table, H_KEYS_OFF, H_KEYS_SIZE};
pub use table_write::{keys_size, set_payload_offsets, write_keys, write_table};
pub use tail_recipe::*;
pub use uses::{Claim, TABLE_ROWS_OWNER, USE_BYTES};
