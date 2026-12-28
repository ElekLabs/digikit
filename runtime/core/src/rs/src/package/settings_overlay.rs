//! A layer over the settings of the modules, given by one service. The runtime has no idea what the layer is for: while a service has set its table
//! (`dkrt_abi::service::SettingsOverlay`: `get`, `put`, `remove` of the module's owner-prefixed entries, with `dkc_settings_overlay_set`), the settings of a module
//! (`dk_settings_get`, `dk_settings_put`, `dk_settings_remove` on a handle from `dk_settings_open`) go through it, over the settings record:
//!
//! - a read returns the layer's value when it holds one, else the record's value;
//! - a write goes to the layer first and then to the record (the record keeps the last used value); a refusal of the layer is the module's answer and the record stays. The layer
//!   answers `E_SET_OFF` when it has nothing to layer now: that is no refusal; every other negative answer is one (`settings::module_put` first asks the
//!   record whether it can take the change, so the record's own refusals come before the layer is written);
//! - the runtime's own keys (effect routes, the selection) are not module settings and stay in the record: they do not pass through here.
//!
//! One provider at a time; its table goes away with the provider's record. The overlay's one user today is described in docs/design/digikit-project.md. All calls run in the
//! UI task. `Provider` owns the table and the record it came from; the free functions at the end are the one static instance the runtime calls.
use core::ptr::addr_of_mut;
use dkrt_abi::service::{SettingsOverlay, SETTINGS_OVERLAY_VERSION};
use dkrt_sdk::proto::{E_SET_OFF, E_SET_VALUE};
use dkrt_sdk::OK;

/// The provider of the layer: the file's record (index + 1; 0 while none) and its table.
pub struct Provider {
    owner: u8,
    table: *const SettingsOverlay,
}

impl Provider {
    pub const fn new() -> Provider {
        Provider {
            owner: 0,
            table: core::ptr::null(),
        }
    }

    /// The service file `source` (record index + 1) gives its table. A table of another version, a second one while another file's is set, or one from outside a file is
    /// refused (left unset); null clears the table of that file. True when a table went away.
    pub unsafe fn set(&mut self, source: u8, table: *const SettingsOverlay) -> bool {
        if table.is_null() {
            return self.withdraw_source(source);
        }
        if (*table).version != SETTINGS_OVERLAY_VERSION || self.owner != 0 || source == 0 {
            return false;
        }
        self.owner = source;
        self.table = table;
        false
    }

    /// The file of record `rec` goes away: its table with it. True when it was the provider's.
    pub fn withdraw(&mut self, rec: usize) -> bool {
        self.withdraw_source(rec as u8 + 1)
    }

    fn withdraw_source(&mut self, source: u8) -> bool {
        if source == 0 || self.owner != source {
            return false;
        }
        *self = Provider::new();
        true
    }

    /// Is a table set?
    pub fn loaded(&self) -> bool {
        !self.table.is_null()
    }

    /// The read: `Some(result)` when the layer holds the key (its length, or `E_SET_VALUE` for a small `out`), `None` when the record decides.
    pub unsafe fn get(&self, id: &[u8], key: &[u8], out: &mut [u8]) -> Option<i32> {
        if self.table.is_null() {
            return None;
        }
        let r = ((*self.table).get)(
            id.as_ptr(),
            id.len() as u32,
            key.as_ptr(),
            key.len() as u32,
            out.as_mut_ptr(),
            out.len() as u32,
        );
        if r >= 0 || r == E_SET_VALUE {
            Some(r)
        } else {
            None
        }
    }

    /// The write, before the record takes the value. No table is nothing to do. `E_SET_OFF` is the provider's answer "I have nothing to layer now":
    /// it is `OK` here and the record alone holds the value. Any other negative answer (`E_SET_FULL`, `E_SET_KEY`, `E_SET_VALUE`, an unexpected
    /// code) is the module's answer, with the record unchanged.
    pub unsafe fn put(&self, id: &[u8], key: &[u8], value: &[u8]) -> i32 {
        if self.table.is_null() {
            return OK;
        }
        nothing_to_layer(self.layer_put(id, key, value))
    }

    /// The remove, before the record drops the key: the answers are those of `put` (`E_SET_OFF` is `OK`, another negative is the module's). A key that is not there is `OK`.
    pub unsafe fn remove(&self, id: &[u8], key: &[u8]) -> i32 {
        if self.table.is_null() {
            return OK;
        }
        nothing_to_layer(self.layer_remove(id, key))
    }

    /// The table's own answer to a write, for a caller that writes the project alone (`Settings` in the project scope): `E_SET_OFF` when no table is set or the provider has
    /// nothing to layer now.
    pub unsafe fn layer_put(&self, id: &[u8], key: &[u8], value: &[u8]) -> i32 {
        if self.table.is_null() {
            return E_SET_OFF;
        }
        ((*self.table).put)(
            id.as_ptr(),
            id.len() as u32,
            key.as_ptr(),
            key.len() as u32,
            value.as_ptr(),
            value.len() as u32,
        )
    }

    /// The table's own answer to a remove (as `layer_put`).
    pub unsafe fn layer_remove(&self, id: &[u8], key: &[u8]) -> i32 {
        if self.table.is_null() {
            return E_SET_OFF;
        }
        ((*self.table).remove)(id.as_ptr(), id.len() as u32, key.as_ptr(), key.len() as u32)
    }

    /// The user removed the module of the file `path`. No table: nobody keeps a list.
    pub unsafe fn module_removed(&self, path: &[u8]) {
        if !self.table.is_null() {
            ((*self.table).module_removed)(path.as_ptr(), path.len() as u32);
        }
    }
}

/// The provider's answer as the module's: `E_SET_OFF` (nothing to layer now) and the non-negative answers are `OK`, every other negative passes through.
fn nothing_to_layer(r: i32) -> i32 {
    if r == E_SET_OFF || r >= 0 {
        OK
    } else {
        r
    }
}

static mut PROVIDER: Provider = Provider::new();

fn provider() -> &'static mut Provider {
    unsafe { &mut *addr_of_mut!(PROVIDER) }
}

/// `dkc_settings_overlay_set`: the service file that runs now gives its table (null: takes it away).
pub unsafe fn set(table: *const SettingsOverlay) {
    let was_loaded = provider().loaded();
    if provider().set(crate::package::resident::dlog::current_source(), table) {
        provider_gone();
    } else if !was_loaded && provider().loaded() {
        crate::package::module_ui::scope_changed();
        crate::package::bindings::project_changed();
    }
}

/// The file of record `rec` goes away: drop its table.
pub unsafe fn withdraw(rec: usize) {
    if provider().withdraw(rec) {
        provider_gone();
    }
}

/// No layer changes values any more: no module waits for a reload because of it.
unsafe fn provider_gone() {
    crate::package::settings_reload::forget_all();
    crate::package::module_ui::scope_changed();
    crate::package::bindings::project_changed();
}

/// Is a table set?
pub unsafe fn loaded() -> bool {
    provider().loaded()
}

pub unsafe fn get(id: &[u8], key: &[u8], out: &mut [u8]) -> Option<i32> {
    provider().get(id, key, out)
}

pub unsafe fn put(id: &[u8], key: &[u8], value: &[u8]) -> i32 {
    provider().put(id, key, value)
}

pub unsafe fn remove(id: &[u8], key: &[u8]) -> i32 {
    provider().remove(id, key)
}

/// The table's own answer to a write (`Provider::layer_put`): the project scope of `Settings`.
pub unsafe fn layer_put(id: &[u8], key: &[u8], value: &[u8]) -> i32 {
    provider().layer_put(id, key, value)
}

/// The table's own answer to a remove (`Provider::layer_remove`).
pub unsafe fn layer_remove(id: &[u8], key: &[u8]) -> i32 {
    provider().layer_remove(id, key)
}

pub unsafe fn module_removed(path: &[u8]) {
    provider().module_removed(path)
}

#[cfg(test)]
mod tests;
