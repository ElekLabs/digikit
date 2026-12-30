//! The device record, as the resident core serves it through the table: the one adapter that writes it. Its value is the key to the table's settings slots
//! (`resident::settings::slots`), and only `package::settings` can make one, so no other code of the package can reach the slots.
use super::DeviceRecord;
use crate::package::resident::settings::slots;

/// The record the resident core keeps (8 KiB, written to the card two seconds after the last change).
pub(crate) struct ResidentRecord(());

impl ResidentRecord {
    pub(super) const fn new() -> ResidentRecord {
        ResidentRecord(())
    }
}

impl DeviceRecord for ResidentRecord {
    unsafe fn get(&self, key: &[u8], out: &mut [u8]) -> i32 {
        (slots(self).get)(
            key.as_ptr(),
            key.len() as u32,
            out.as_mut_ptr(),
            out.len() as u32,
        )
    }

    unsafe fn put(&self, key: &[u8], value: &[u8]) -> i32 {
        (slots(self).put)(
            key.as_ptr(),
            key.len() as u32,
            value.as_ptr(),
            value.len() as u32,
        )
    }

    unsafe fn module_client(&self) -> i32 {
        (slots(self).module_client)()
    }

    unsafe fn module_get(&self, client: u32, key: *const u8, out: *mut u8, cap: u32) -> i32 {
        (slots(self).module_get)(client, key, out, cap)
    }

    unsafe fn module_put(&self, client: u32, key: *const u8, value: *const u8, len: u32) -> i32 {
        (slots(self).module_put)(client, key, value, len)
    }

    unsafe fn module_remove(&self, client: u32, key: *const u8) -> i32 {
        (slots(self).module_remove)(client, key)
    }

    unsafe fn capacity(&self) -> (u32, u32) {
        let mut out = [0u32; 2];
        (slots(self).capacity)(out.as_mut_ptr());
        (out[0], out[1])
    }
}
