//! `Settings`: the one interface that decides where a setting is saved (docs/plans/extensible-architecture.md, section 4.9).
//!
//! A setting lives in a **scope**: the current project (`ProjectLayer`: the file the project service holds) or the device (`DeviceRecord`: the record on the card, for every
//! project). The owner of a setting (`Owner`: a module, a service or the bindings) spells its key. `Settings` holds no state: the two ports are the only places a setting is
//! written, and `DeviceRecord`'s adapter can be made here alone, so in the package nothing else reaches the record's settings slots. The resident core is below the
//! package and writes its own entries of the record directly (the boot selection, the panic record `dk/fault` of `fault.rs`): they do not pass through here.
//!
//! - `get` answers with the value that applies: the project's, else the device's. `get_from` reads one scope.
//! - `put` and `remove` name the scope. A project write with no project to hold it is `Refusal::NoProject`: it never falls back to the device, so a scope does not change
//!   in silence. A service has no project scope (`Refusal::Scope`), and so does scope 0 (`Scope::from_code`).
//! - A module's `dk_settings_get` is `module_get`: the resident core reads the handle's key, the project's value first, as `get` does for an owner.
//! - A module's `dk_settings_put` and `dk_settings_remove` are a rule of their own: `put_with_card_copy` and `remove_with_card_copy` save to the project and remember the value
//!   on the card, so that a new project starts with the last used values. The resident core runs that sequence (the record's room is asked first, then the project layer
//!   takes the value, then the record), and this module calls it as it is.
//!
//! All calls run in the UI task.
mod device_record;
mod project_layer;

pub(crate) use device_record::ResidentRecord;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_refusal::Refusal;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::proto::{E_SET_KEY, E_SET_NOKEY, E_SET_OFF};
use dkrt_sdk::settings::KEY_MAX;
pub(crate) use project_layer::ProjectOverlay;

/// The project layer: the values of the current project, filed under the module's id.
pub(crate) trait ProjectLayer {
    /// Is a layer set?
    fn loaded(&self) -> bool;
    /// The value the layer holds for `<id>/<key>`: its length (or `E_SET_VALUE` for a small `out`), `None` when it holds none.
    unsafe fn get(&self, id: &[u8], key: &[u8], out: &mut [u8]) -> Option<i32>;
    /// The layer's own answer: 0, a refusal, or `E_SET_OFF` when it has nothing to hold now (no project).
    unsafe fn put(&self, id: &[u8], key: &[u8], value: &[u8]) -> i32;
    /// As `put`.
    unsafe fn remove(&self, id: &[u8], key: &[u8]) -> i32;
}

/// The record on the card. Keys are the stored ones (`Owner::stored_key`).
pub(crate) trait DeviceRecord {
    unsafe fn get(&self, key: &[u8], out: &mut [u8]) -> i32;
    unsafe fn put(&self, key: &[u8], value: &[u8]) -> i32;
    /// The handle of the module that runs its `init` (`dk_settings_open`).
    unsafe fn module_client(&self) -> i32;
    /// The module's read as the resident core runs it: the project layer's value, else the record's.
    unsafe fn module_get(&self, client: u32, key: *const u8, out: *mut u8, cap: u32) -> i32;
    /// The module's write as the resident core runs it: the record is asked, the project layer takes the value, the record takes it.
    unsafe fn module_put(&self, client: u32, key: *const u8, value: *const u8, len: u32) -> i32;
    /// The module's remove, in the same order.
    unsafe fn module_remove(&self, client: u32, key: *const u8) -> i32;
    /// The area of the record and what it uses now.
    unsafe fn capacity(&self) -> (u32, u32);
}

/// The settings of the runtime, over the two ports.
pub(crate) struct Settings<P, D> {
    project: P,
    device: D,
}

/// The settings of this device: the project service's layer over the resident record.
pub(crate) const fn settings() -> Settings<ProjectOverlay, ResidentRecord> {
    Settings::new(ProjectOverlay, ResidentRecord::new())
}

fn stored(owner: Owner, key: &[u8], out: &mut [u8; KEY_MAX]) -> Result<usize, Refusal> {
    owner.stored_key(key, out).ok_or(Refusal::Store(E_SET_KEY))
}

fn done(status: i32) -> Result<(), Refusal> {
    Refusal::of_status(status).map(|_| ())
}

impl<P: ProjectLayer, D: DeviceRecord> Settings<P, D> {
    pub(crate) const fn new(project: P, device: D) -> Self {
        Settings { project, device }
    }

    /// The value that applies: the project's when the layer holds one (a module or the bindings), else the device's. The length, or the store's refusal
    /// (`E_SET_NOKEY`, `E_SET_VALUE` for a small `out`, `E_SET_KEY`, `E_SET_OFF`).
    pub(crate) unsafe fn get(
        &self,
        owner: Owner,
        key: &[u8],
        out: &mut [u8],
    ) -> Result<u32, Refusal> {
        let mut k = [0u8; KEY_MAX];
        let n = stored(owner, key, &mut k)?;
        if let Some(id) = owner.project_id() {
            if let Some(r) = self.project.get(id, key, out) {
                return Refusal::of_status(r);
            }
        }
        Refusal::of_status(self.device.get(&k[..n], out))
    }

    /// The value of one scope. A project without the key (or no project) is `E_SET_NOKEY`.
    pub(crate) unsafe fn get_from(
        &self,
        scope: Scope,
        owner: Owner,
        key: &[u8],
        out: &mut [u8],
    ) -> Result<u32, Refusal> {
        if !owner.allows(scope) {
            return Err(Refusal::Scope);
        }
        let mut k = [0u8; KEY_MAX];
        let n = stored(owner, key, &mut k)?;
        match (scope, owner.project_id()) {
            (Scope::Project, Some(id)) => match self.project.get(id, key, out) {
                Some(r) => Refusal::of_status(r),
                None => Err(Refusal::Store(E_SET_NOKEY)),
            },
            _ => Refusal::of_status(self.device.get(&k[..n], out)),
        }
    }

    /// Save `value` in one scope. Project: `NoProject` when no layer is set or it has nothing to hold now. Device: the record alone.
    pub(crate) unsafe fn put(
        &self,
        scope: Scope,
        owner: Owner,
        key: &[u8],
        value: &[u8],
    ) -> Result<(), Refusal> {
        if !owner.allows(scope) {
            return Err(Refusal::Scope);
        }
        let mut k = [0u8; KEY_MAX];
        let n = stored(owner, key, &mut k)?;
        match (scope, owner.project_id()) {
            (Scope::Project, Some(id)) => {
                self.project_loaded()?;
                self.project_answer(self.project.put(id, key, value))
            }
            _ => done(self.device.put(&k[..n], value)),
        }
    }

    /// Remove `key` from the project; a key that is not there is no refusal. `Scope::Device` is `Refusal::Scope` for every owner: the resident table has no remove that
    /// leaves the project layer alone, and a new resident entry needs the Phase 5 flash.
    pub(crate) unsafe fn remove(
        &self,
        scope: Scope,
        owner: Owner,
        key: &[u8],
    ) -> Result<(), Refusal> {
        let (Scope::Project, Some(id)) = (scope, owner.project_id()) else {
            return Err(Refusal::Scope);
        };
        stored(owner, key, &mut [0u8; KEY_MAX])?;
        self.project_loaded()?;
        self.project_answer(self.project.remove(id, key))
    }

    fn project_loaded(&self) -> Result<(), Refusal> {
        if self.project.loaded() {
            Ok(())
        } else {
            Err(Refusal::NoProject)
        }
    }

    /// The layer's answer to a write: `E_SET_OFF` is no project, another negative is its refusal.
    fn project_answer(&self, status: i32) -> Result<(), Refusal> {
        if status == E_SET_OFF {
            return Err(Refusal::NoProject);
        }
        done(status)
    }

    /// A module's `dk_settings_get`: the length, or the store's refusal. `key` is NUL-terminated, `out` has `cap` bytes.
    pub(crate) unsafe fn module_get(
        &self,
        client: u32,
        key: *const u8,
        out: *mut u8,
        cap: u32,
    ) -> Result<u32, Refusal> {
        Refusal::of_status(self.device.module_get(client, key, out, cap))
    }

    /// A module's `dk_settings_put`: the record is asked, then the project takes the value (when there is a project), then the record keeps it as the last used value. The
    /// resident core runs the sequence. `key` is NUL-terminated, `value` has `len` bytes.
    pub(crate) unsafe fn put_with_card_copy(
        &self,
        client: u32,
        key: *const u8,
        value: *const u8,
        len: u32,
    ) -> Result<(), Refusal> {
        done(self.device.module_put(client, key, value, len))
    }

    /// A module's `dk_settings_remove`: the same order as `put_with_card_copy`.
    pub(crate) unsafe fn remove_with_card_copy(
        &self,
        client: u32,
        key: *const u8,
    ) -> Result<(), Refusal> {
        done(self.device.module_remove(client, key))
    }

    /// The handle `dk_settings_open` gives the module that runs its `init`: positive, or a negative status.
    pub(crate) unsafe fn module_client(&self) -> i32 {
        self.device.module_client()
    }

    /// The record's area and what it uses now.
    pub(crate) unsafe fn capacity(&self) -> (u32, u32) {
        self.device.capacity()
    }
}

#[cfg(test)]
mod tests;
