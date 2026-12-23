//! The device record, as the resident core serves it through the table: the one adapter that writes it. `Settings` is its only caller (the module is private to
//! `package::settings`), so no other code can save to the card.
use super::DeviceRecord;
use crate::package::resident::table;
use dkrt_sdk::proto::E_SET_SCOPE;

/// The record the resident core keeps (8 KiB, written to the card two seconds after the last change).
#[derive(Clone, Copy)]
pub(crate) struct ResidentRecord;

impl DeviceRecord for ResidentRecord {
    unsafe fn get(&self, key: &[u8], out: &mut [u8]) -> i32 {
        (table().settings.get)(
            key.as_ptr(),
            key.len() as u32,
            out.as_mut_ptr(),
            out.len() as u32,
        )
    }

    unsafe fn put(&self, key: &[u8], value: &[u8]) -> i32 {
        (table().settings.put)(
            key.as_ptr(),
            key.len() as u32,
            value.as_ptr(),
            value.len() as u32,
        )
    }

    /// The resident table has no remove that leaves the project layer alone (`module_remove` also removes the project's key): the device-scope remove waits for the
    /// Phase 5 flash.
    unsafe fn remove(&self, _key: &[u8]) -> i32 {
        E_SET_SCOPE
    }

    unsafe fn module_client(&self) -> i32 {
        (table().settings.module_client)()
    }

    unsafe fn module_put(&self, client: u32, key: *const u8, value: *const u8, len: u32) -> i32 {
        (table().settings.module_put)(client, key, value, len)
    }

    unsafe fn module_remove(&self, client: u32, key: *const u8) -> i32 {
        (table().settings.module_remove)(client, key)
    }

    unsafe fn capacity(&self) -> (u32, u32) {
        let mut out = [0u32; 2];
        (table().settings.capacity)(out.as_mut_ptr());
        (out[0], out[1])
    }
}
