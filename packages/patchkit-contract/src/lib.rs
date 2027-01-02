//! patchkit-contract: The SDK contract and the declarations of services, shortcuts and platform tables, with the generators that render from them.
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
extern crate patchkit_firmware;

pub mod abigen;
pub mod catalogue;
pub mod declaration_feature;
pub mod expr;
pub mod fwnames;
pub mod platform_tables;
pub mod registration_floor;
pub mod reply_layout;
pub mod resource;
pub mod sdkgen;
pub mod service_catalogue;
pub mod service_decl;
pub mod service_pools;
pub mod service_record;
pub mod service_registry;
pub mod service_use;
pub mod stock_keys;
pub mod tail_text;
pub(crate) use patchkit_firmware::devdata;
pub(crate) use patchkit_firmware::error;
