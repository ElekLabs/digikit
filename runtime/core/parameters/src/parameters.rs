//! One request, start to end: the store that owns the parameter, the gate, the value in the firmware and the redraw. It knows no service by name.
use crate::page_refresh::{PageRefresh, Screen};
use crate::stored_value::{ParameterFirmware, StoredValue};
use crate::stores::{Store, Stores};
use crate::write_gate::{Moment, WriteGate};
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::{ParameterInfo, Row, Track};
use dkrt_abi::provider::Status;
use dkrt_sdk::E_NOT_FOUND;

/// The cursor `next` starts from: no parameter has this id.
const START: TargetId = TargetId::new(0, 0);

/// The parameter store of the device. Every call is for the UI task.
pub struct Parameters {
    refresh: PageRefresh,
}

impl Parameters {
    pub const fn new() -> Parameters {
        Parameters {
            refresh: PageRefresh::new(),
        }
    }

    /// The parameter `id` of the module `module`, by their ids as text.
    pub fn find(
        &self,
        stores: &Stores,
        moment: &Moment<impl Fn() -> bool>,
        module: &[u8],
        id: &[u8],
    ) -> Result<TargetId, Status> {
        WriteGate::caller(moment)?;
        let target = TargetId::new(
            dkheader::name_hash_bytes(module),
            dkheader::name_hash_bytes(id),
        );
        stores.owner_of(target)?;
        Ok(target)
    }

    /// The parameter after `after`, over all services; the first one after an all-zero id. `E_NOT_FOUND` after the last, and for an `after` that is gone.
    pub fn next(
        &self,
        stores: &Stores,
        moment: &Moment<impl Fn() -> bool>,
        after: TargetId,
    ) -> Result<TargetId, Status> {
        WriteGate::caller(moment)?;
        let mut found = after == START;
        for store in stores.each() {
            let mut index = 0;
            while let Some(id) = store.id_at(index)? {
                if found {
                    return Ok(id);
                }
                found = id == after;
                index += 1;
            }
        }
        Err(E_NOT_FOUND)
    }

    /// The facts of `id`, written to `out`; a refusal leaves it as it was.
    pub fn info(
        &self,
        stores: &Stores,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        out: &mut ParameterInfo,
    ) -> Result<(), Status> {
        WriteGate::caller(moment)?;
        Self::owned(stores, id, out).map(|_| ())
    }

    /// The stored value, not what an LFO makes of it.
    pub fn get(
        &self,
        stores: &Stores,
        firmware: &impl ParameterFirmware,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: Track,
    ) -> Result<i32, Status> {
        Ok(Self::place(stores, firmware, moment, id, track, false)?.read())
    }

    /// Write the base value, which the firmware limits to the parameter's range. A refusal writes nothing.
    pub fn set(
        &self,
        stores: &Stores,
        firmware: &impl ParameterFirmware,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: Track,
        value: i32,
    ) -> Result<(), Status> {
        Self::place(stores, firmware, moment, id, track, true)?.write(value);
        self.refresh.ask();
        Ok(())
    }

    /// The service that owns `id`, its number there and, in `info`, its facts.
    #[inline(never)]
    fn owned(
        stores: &Stores,
        id: TargetId,
        info: &mut ParameterInfo,
    ) -> Result<(Store, Row), Status> {
        let (store, row) = stores.owner_of(id)?;
        store.info(row, info)?;
        Ok((store, row))
    }

    /// The one way to a value in the firmware, for a read and for a `write`: find the owner, judge, place. The store's calls are over before the caller reaches the
    /// firmware's setter, which may call back into the service.
    #[inline(never)]
    fn place<'f, F: ParameterFirmware>(
        stores: &Stores,
        firmware: &'f F,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: Track,
        write: bool,
    ) -> Result<StoredValue<'f, F>, Status> {
        WriteGate::caller(moment)?;
        let mut info = ParameterInfo::EMPTY;
        let (store, row) = Self::owned(stores, id, &mut info)?;
        let admitted = WriteGate::judge(moment, &info, track, write)?;
        let code = store.row_code(row, admitted.track())?;
        StoredValue::at(firmware, code, admitted)
    }

    /// Once per UI pass.
    pub fn flush(&self, screen: &impl Screen) {
        self.refresh.flush(screen);
    }
}

impl Default for Parameters {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
