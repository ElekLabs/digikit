//! The saved value and the verbs that change it: `load`, `save` and `delete`. The value is the records as they lie in the table, one for the device. A value of a later
//! version (another length, or a record with a target this one does not know) stays in the store and is not used; nothing is saved over it.
use super::{Mapping, Mappings, EMPTY, MODULE, SLOTS};
use core::sync::atomic::Ordering;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::proto::{E_SET_NOKEY, E_SET_VALUE};
use dkrt_sdk::{E_RUNTIME, E_TABLE_FULL};

const OWNER: Owner<'static> = Owner::service(b"midi");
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
        self.top.store(0, Ordering::Release);
        // SAFETY: no slot is live, so only this task reads the records
        unsafe { core::ptr::write_bytes(self.bytes(), 0, SAVED_LEN) };
    }

    /// Read the saved value into the table; every slot is dead after it. `E_RUNTIME`: the store holds a later version. Another error: the store did not answer, so
    /// ask again.
    ///
    /// # Safety
    /// UI task only.
    pub unsafe fn load<C: CoreApi>(&self, core: &C) -> Result<(), Status> {
        self.clear();
        // SAFETY: the bytes are the table's own and no slot is live
        let bytes = unsafe { core::slice::from_raw_parts_mut(self.bytes(), SAVED_LEN) };
        // SAFETY: the caller is the UI task
        let n = unsafe { core.settings_get_from(Scope::Device, &OWNER, KEY, bytes) }.status();
        if n == E_SET_NOKEY {
            self.clear();
            return Ok(());
        }
        let mut result = match n {
            n if n == SAVED_LEN as i32 => Ok(()),
            n if n >= 0 || n == E_SET_VALUE => Err(E_RUNTIME),
            status => Err(status),
        };
        for slot in 0..SLOTS {
            match self.record(slot).target {
                EMPTY => {}
                target if target <= MODULE && result.is_ok() => {
                    self.top.store(slot as u8 + 1, Ordering::Release);
                }
                _ => result = Err(E_RUNTIME),
            }
        }
        if result.is_err() {
            self.clear();
        }
        result
    }

    /// Put `record` in `slot` and save; a store that refuses leaves the slot as it was.
    ///
    /// # Safety
    /// UI task only.
    unsafe fn change<C: CoreApi>(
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

    /// Save `record` in the place of the mapping with its source, track and knob, else in the first empty slot; the slot's number. It is dead until the tick finds
    /// its knob. The same record again writes nothing.
    ///
    /// # Safety
    /// UI task only, after `load`.
    pub unsafe fn save<C: CoreApi>(&self, core: &C, record: &Mapping) -> Result<usize, Status> {
        let mut free = SLOTS;
        for slot in (0..SLOTS).rev() {
            let there = self.record(slot);
            if there.target == EMPTY {
                free = slot;
            } else if there.same(record) {
                if there == record {
                    return Ok(slot);
                }
                free = slot;
                break;
            }
        }
        if free == SLOTS {
            return Err(E_TABLE_FULL);
        }
        // SAFETY: as above
        unsafe { self.change(core, free, record) }?;
        Ok(free)
    }

    /// Delete the mapping in `slot`. An empty slot is left as it is.
    ///
    /// # Safety
    /// UI task only, after `load`.
    #[inline]
    pub unsafe fn delete<C: CoreApi>(&self, core: &C, slot: usize) -> Result<(), Status> {
        if self.record(slot).target == EMPTY {
            return Ok(());
        }
        // SAFETY: as above
        unsafe { self.change(core, slot, &Mapping::NONE) }
    }
}
