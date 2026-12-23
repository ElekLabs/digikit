//! The project layer, as the service that holds the project gives it: the adapter over the settings overlay's `Provider` (its table is unchanged).
use super::ProjectLayer;
use crate::package::settings_overlay;

/// The overlay the project service set, or none.
#[derive(Clone, Copy)]
pub(crate) struct ProjectOverlay;

impl ProjectLayer for ProjectOverlay {
    fn loaded(&self) -> bool {
        unsafe { settings_overlay::loaded() }
    }

    unsafe fn get(&self, id: &[u8], key: &[u8], out: &mut [u8]) -> Option<i32> {
        settings_overlay::get(id, key, out)
    }

    unsafe fn put(&self, id: &[u8], key: &[u8], value: &[u8]) -> i32 {
        settings_overlay::layer_put(id, key, value)
    }

    unsafe fn remove(&self, id: &[u8], key: &[u8]) -> i32 {
        settings_overlay::layer_remove(id, key)
    }
}
