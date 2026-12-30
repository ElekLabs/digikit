//! The saved value and the verbs that change it: `load`, `add`, `change` and `delete`. No write changes or removes a mapping that its caller did not see. The value is the records as they lie in the table, one for the device. A record that is
//! not [valid](Mapping::valid) stays in its slot and in the store byte for byte. A value of another length stays in the store and is not used; nothing is saved over it.
use super::{Mapping, Mappings, SLOTS};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::proto::{E_SET_NOKEY, E_SET_VALUE};
use dkrt_sdk::{E_CHANGED, E_EXISTS, E_RANGE, E_RUNTIME, E_TABLE_FULL};

const OWNER: Owner<'static> = Owner::service(b"midi");
/// The value fills the 1,024 bytes of a setting, so it has no version byte: a different layout takes another key.
const KEY: &[u8] = b"map";
/// The bytes of the saved value.
pub const SAVED_LEN: usize = SLOTS * core::mem::size_of::<Mapping>();

impl Mappings {
    /// The table as the saved value.
    fn bytes(&self) -> *mut u8 {
        self.records.get().cast()
    }

    /// Empty the records. Only while no slot is live (before the load, and after one that did not work).
    fn clear(&self) {
        // SAFETY: no slot is live, so only this task reads the records
        unsafe { core::ptr::write_bytes(self.bytes(), 0, SAVED_LEN) };
    }

    /// Read the saved value into the table; every slot is dead after it. `E_RUNTIME`: the store holds a value of another length. Another error: the store did not
    /// answer, so ask again.
    ///
    /// # Safety
    /// UI task only.
    pub unsafe fn load<C: CoreApi>(&self, core: &C) -> Result<(), Status> {
        self.clear();
        // SAFETY: the bytes are the table's own and no slot is live
        let bytes = unsafe { core::slice::from_raw_parts_mut(self.bytes(), SAVED_LEN) };
        // SAFETY: the caller is the UI task
        let n = unsafe { core.settings_get_from(Scope::Device, &OWNER, KEY, bytes) }.status();
        if n == SAVED_LEN as i32 {
            return Ok(());
        }
        self.clear();
        match n {
            E_SET_NOKEY => Ok(()),
            n if n >= 0 || n == E_SET_VALUE => Err(E_RUNTIME),
            status => Err(status),
        }
    }

    /// Put `record` in `slot` and save once; a store that refuses leaves the slot as it was.
    ///
    /// Each caller compares and then calls this, all in one call of the UI task, the only writer. No other work comes between: on the device scope `settings_put`
    /// only copies the value into the record in memory and marks it for a later write to the card (`settings::put` of the runtime core); it calls no module and no
    /// service.
    ///
    /// # Safety
    /// UI task only.
    unsafe fn put<C: CoreApi>(
        &self,
        core: &C,
        slot: usize,
        record: &Mapping,
    ) -> Result<(), Status> {
        let (old, live) = (*self.record(slot), self.live(slot));
        self.write(slot, record);
        // SAFETY: the bytes are the table's own; only the UI task, which is here, writes them
        let bytes = unsafe { core::slice::from_raw_parts(self.bytes(), SAVED_LEN) };
        // SAFETY: the caller is the UI task
        let reply = unsafe { core.settings_put(Scope::Device, &OWNER, KEY, bytes) };
        if reply.is_ok() {
            return Ok(());
        }
        self.write(slot, &old);
        self.set_live(slot, live);
        Err(reply.status())
    }

    /// The first slot but `but` with a mapping of the source, track and knob of `record`.
    fn holder(&self, record: &Mapping, limits: &TrackLimits, but: usize) -> Option<usize> {
        let mut slot = 0;
        while slot < SLOTS {
            let there = self.record(slot);
            if slot != but && there.valid(limits) && there.same(record) {
                return Some(slot);
            }
            slot += 1;
        }
        None
    }

    /// Add `record`, which is [valid](Mapping::valid), in the first empty slot, and give that slot. When a mapping has its source, track and knob already, that
    /// one stays as it is, with its range, and its slot is the answer. The slot of a new mapping is dead until the tick finds its knob.
    ///
    /// # Safety
    /// UI task only, after `load`.
    pub unsafe fn add<C: CoreApi>(
        &self,
        core: &C,
        record: &Mapping,
        limits: &TrackLimits,
    ) -> Result<usize, Status> {
        if let Some(slot) = self.holder(record, limits, SLOTS) {
            return Ok(slot);
        }
        let mut free = 0;
        while free < SLOTS && !self.record(free).is_empty() {
            free += 1;
        }
        if free == SLOTS {
            return Err(E_TABLE_FULL);
        }
        // SAFETY: as above
        unsafe { self.put(core, free, record) }?;
        Ok(free)
    }

    /// Put `record`, which is [valid](Mapping::valid), in the place of the record `was` that the caller saw in `slot`. A slot that holds `record` already is left
    /// as it is. A slot that holds anything else is not written (`E_CHANGED`), and neither is one with a record this version cannot use (`E_RUNTIME`). `E_EXISTS`:
    /// another slot has the source, track and knob of `record`.
    ///
    /// # Safety
    /// UI task only, after `load`.
    pub unsafe fn change<C: CoreApi>(
        &self,
        core: &C,
        slot: usize,
        was: &Mapping,
        record: &Mapping,
        limits: &TrackLimits,
    ) -> Result<usize, Status> {
        if slot >= SLOTS {
            return Err(E_RANGE);
        }
        let there = self.record(slot);
        if there == record {
            return Ok(slot);
        }
        if there.is_empty() || there != was {
            return Err(E_CHANGED);
        }
        if !there.valid(limits) {
            return Err(E_RUNTIME);
        }
        if self.holder(record, limits, slot).is_some() {
            return Err(E_EXISTS);
        }
        // SAFETY: as above
        unsafe { self.put(core, slot, record) }?;
        Ok(slot)
    }

    /// Delete the mapping `was` that the caller saw in `slot`, also one this version cannot use. An empty slot is left as it is; a slot that holds another record
    /// is not written (`E_CHANGED`).
    ///
    /// # Safety
    /// UI task only, after `load`.
    #[inline]
    pub unsafe fn delete<C: CoreApi>(
        &self,
        core: &C,
        slot: usize,
        was: &Mapping,
    ) -> Result<(), Status> {
        if slot >= SLOTS {
            return Err(E_RANGE);
        }
        let there = self.record(slot);
        if there.is_empty() {
            return Ok(());
        }
        if there != was {
            return Err(E_CHANGED);
        }
        // SAFETY: as above
        unsafe { self.put(core, slot, &Mapping::NONE) }
    }
}
