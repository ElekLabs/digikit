//! The pool of module screens of core/ui (the contract is `runtime/platform/ui/src/view_pool.h`).
//!
//! - [`ViewPool`]: the four slots, the count of synthetic deliveries, the firmware table and the defer queue; one verb per file in `view_pool/`.
//! - [`ViewSlot`]: the state of one view; its verbs are the only writers.
//! - [`ViewHandle`], [`SlotCookie`], [`SlotIndex`]: the packings of a handle, of a cookie and the typed slot number.
//! - [`ViewDesc`], [`InputEvent`], [`ViewFirmware`]: the C structs `dk_ui_view_desc`, `dk_input_event` and `ui_view_fw`.
//! - [`KeyDefer`]: the key-release queue of `key_defer.c`.
//!
//! The pool holds no firmware: everything that touches a firmware view goes through [`ViewFirmware`]. Every call into a module or into the firmware may re-enter the pool, so the pool is `&self` over `Cell`s;
//! a callback and its argument are copied out of a slot before the call and a state that matters after it is read again. The C ABI of `view_pool.h` is `../src/rs/src/seams.rs`: the object crate
//! (`../src/rs`) owns the one pool of the image and the host tests own theirs, and both compile that one file. UI task only; no allocation, no `core::fmt`, no panic path (every slot is a typed [`SlotIndex`]).
#![cfg_attr(not(test), no_std)]

mod chord_list;
mod input_event;
mod key_default;
mod key_defer;
mod logical_key;
mod open_error;
mod slot_cookie;
mod slot_index;
mod text_page;
mod top_page;
mod view_desc;
mod view_firmware;
mod view_handle;
mod view_pool;
mod view_slot;

pub use input_event::InputEvent;
pub use key_defer::{DeferFn, KeyDefer};
pub use open_error::OpenError;
pub use slot_cookie::SlotCookie;
pub use slot_index::SlotIndex;
pub use text_page::{TextPage, TextStep};
pub use top_page::TopPage;
pub use view_desc::{ClosedFn, DrawFn, InputFn, TickFn, ViewDesc};
pub use view_firmware::ViewFirmware;
pub use view_handle::ViewHandle;
pub use view_pool::ViewPool;
