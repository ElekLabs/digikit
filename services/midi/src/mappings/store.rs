//! The saved value and the verbs that change it: `load`, `save` and `delete`. The value is the records as they lie in the table, one for the device. A record that is
//! not [valid](Mapping::valid) stays in its slot and in the store byte for byte. A value of another length stays in the store and is not used; nothing is saved over it.
use super::{Mapping, Mappings, SLOTS};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::proto::{E_SET_NOKEY, E_SET_VALUE};
use dkrt_sdk::{E_CHANGED, E_RANGE, E_RUNTIME, E_TABLE_FULL};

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

    /// Put `record` in `slot`, empty the slot `gone` (`slot` for none), and save once; a store that refuses leaves both as they were.
    ///
    /// # Safety
    /// UI task only.
    unsafe fn change<C: CoreApi>(
        &self,
        core: &C,
        slot: usize,
        record: &Mapping,
        gone: usize,
    ) -> Result<(), Status> {
        // with no slot to empty, `gone` is `slot`: emptied, then written; and put back twice, which does no harm
        let (old, live) = (*self.record(slot), self.live(slot));
        let (other, other_live) = (*self.record(gone), self.live(gone));
        self.write(gone, &Mapping::NONE);
        self.write(slot, record);
        // SAFETY: the bytes are the table's own; only the UI task, which is here, writes them
        let bytes = unsafe { core::slice::from_raw_parts(self.bytes(), SAVED_LEN) };
        // SAFETY: the caller is the UI task
        let reply = unsafe { core.settings_put(Scope::Device, &OWNER, KEY, bytes) };
        if reply.is_ok() {
            return Ok(());
        }
        self.write(gone, &other);
        self.set_live(gone, other_live);
        self.write(slot, &old);
        self.set_live(slot, live);
        Err(reply.status())
    }

    /// Save `record`, which is [valid](Mapping::valid), and give its slot. `seen` is the slot and the record that the caller saw there, `None` for a new mapping.
    ///
    /// With `seen` the record takes the place of the one seen: a slot that holds `record` already is left as it is, and a slot that holds anything else is not
    /// written (`E_CHANGED`). Without it the record takes the slot of the mapping with its source, track and knob, else the first empty one. A different slot with
    /// the same source, track and knob is emptied in the same write. A slot that holds a record this version cannot use is never written (`E_RUNTIME`). The slot is
    /// dead until the tick finds its knob. The same record again writes nothing.
    ///
    /// The compare and the write are one call of the UI task, the only writer, and nothing between them runs other UI work (the settings store takes the value in
    /// memory), so no other change can come between.
    ///
    /// # Safety
    /// UI task only, after `load`.
    pub unsafe fn save<C: CoreApi>(
        &self,
        core: &C,
        seen: Option<(usize, &Mapping)>,
        record: &Mapping,
        limits: &TrackLimits,
    ) -> Result<usize, Status> {
        // `SLOTS`: none
        let at = match seen {
            None => SLOTS,
            Some((slot, _)) if slot >= SLOTS => return Err(E_RANGE),
            Some((slot, was)) => {
                let there = self.record(slot);
                if there == record {
                    return Ok(slot);
                }
                if there != was {
                    return Err(E_CHANGED);
                }
                if !there.is_empty() && !there.valid(limits) {
                    return Err(E_RUNTIME);
                }
                slot
            }
        };
        // `SLOTS`: none
        let (mut same, mut free) = (SLOTS, SLOTS);
        let mut slot = SLOTS;
        while slot > 0 {
            slot -= 1;
            let there = self.record(slot);
            if there.is_empty() {
                free = slot;
            } else if at != slot && there.valid(limits) && there.same(record) {
                same = slot;
            }
        }
        let slot = if at < SLOTS {
            at
        } else if same < SLOTS {
            same
        } else if free < SLOTS {
            free
        } else {
            return Err(E_TABLE_FULL);
        };
        let gone = if same < SLOTS { same } else { slot };
        if gone != slot || self.record(slot) != record {
            // SAFETY: as above
            unsafe { self.change(core, slot, record, gone) }?;
        }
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
        unsafe { self.change(core, slot, &Mapping::NONE, slot) }
    }
}
