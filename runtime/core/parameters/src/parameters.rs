//! One request, start to end: the declared parameter, the gate, the row of the service that owns it, the value in the firmware and the redraw. It knows no service by name.
use crate::declarations::{Declarations, Listing};
use crate::device::Device;
use crate::located::Located;
use crate::page_refresh::{PageRefresh, Screen};
use crate::stored_value::{ParameterFirmware, StoredValue, Write};
use crate::stores::Stores;
use crate::write_gate::{Moment, WriteGate};
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::{ParameterInfo, ParameterRange, Track, DEVICE_KNOBS};
use dkrt_abi::provider::Status;
use dkrt_sdk::E_NOT_FOUND;

/// The cursor `next` starts from: no parameter has this id.
const START: TargetId = TargetId::new(0, 0);

/// A value that a call reached.
enum Reached<'f, F: ParameterFirmware> {
    /// In the firmware.
    Stored(StoredValue<'f, F>),
    /// A setting's word, at this address, with its range.
    Word(u32, ParameterRange),
}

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
        declarations: &impl Declarations,
        moment: &Moment<impl Fn() -> bool>,
        module: &[u8],
        id: &[u8],
    ) -> Result<TargetId, Status> {
        WriteGate::caller(moment)?;
        let target = TargetId::new(
            dkheader::name_hash_bytes(module),
            dkheader::name_hash_bytes(id),
        );
        Listing::new(declarations).seek(target)?;
        Ok(target)
    }

    /// The parameter after `after`. From an all-zero id it goes over the parameters of all modules, and never into the device's knobs, so that a module's list does
    /// not grow with what else is loaded; after a knob of the device it goes over those knobs. `E_NOT_FOUND` after the last, and for an `after` that is gone. It
    /// follows the last knob of that name: a file from elsewhere may name two alike, and the list must still end.
    pub fn next(
        &self,
        declarations: &impl Declarations,
        stores: &Stores,
        moment: &Moment<impl Fn() -> bool>,
        after: TargetId,
    ) -> Result<TargetId, Status> {
        WriteGate::caller(moment)?;
        if after.module.0 == DEVICE_KNOBS {
            return stores
                .device_knob_next(Some(after.item.0))
                .map(TargetId::device);
        }
        let mut listing = Listing::new(declarations);
        let (mut passed, mut next) = (after == START, None);
        while let Some(read) = listing.advance() {
            if read == after {
                (passed, next) = (true, None);
            } else if passed && next.is_none() {
                next = Some(read);
            }
        }
        next.ok_or(E_NOT_FOUND)
    }

    /// The facts of `id`, written to `out`; a refusal leaves it as it was. The range and the default are those of the firmware's row.
    pub fn info(
        &self,
        device: &Device<impl Declarations, impl ParameterFirmware>,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        out: &mut ParameterInfo,
    ) -> Result<(), Status> {
        WriteGate::caller(moment)?;
        let mut info = ParameterInfo::EMPTY;
        let at = Located::find(device.declarations, id, &mut info)?;
        if !matches!(at, Located::Word(_)) {
            at.row(device.stores, None, &mut info)?;
        }
        *out = info;
        Ok(())
    }

    /// The stored value, not what an LFO makes of it.
    pub fn get(
        &self,
        device: &Device<impl Declarations, impl ParameterFirmware>,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: Track,
    ) -> Result<i32, Status> {
        Ok(match Self::place(device, moment, id, track, None)? {
            Reached::Stored(value) => value.read(),
            Reached::Word(address, _) => device.declarations.word(address),
        })
    }

    /// Write `value`, which the firmware limits to the parameter's range, as `write` says. A setting of a module is limited here. A refusal writes nothing.
    pub fn set(
        &self,
        device: &Device<impl Declarations, impl ParameterFirmware>,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: Track,
        value: i32,
        write: Write,
    ) -> Result<(), Status> {
        match Self::place(device, moment, id, track, Some(write))? {
            Reached::Stored(stored) => {
                stored.write(value, write);
                self.refresh.ask();
            }
            Reached::Word(address, range) => {
                let value = value.max(range.min).min(range.max);
                device.declarations.set_word(address, value);
            }
        }
        Ok(())
    }

    /// The one way to a value, for a read and for a `write`: find the declaration, judge, ask the owner for the row. The store's call is over before the
    /// caller reaches the firmware's setter, which may call back into the service.
    #[inline(never)]
    fn place<'f, F: ParameterFirmware>(
        device: &Device<'f, impl Declarations, F>,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: Track,
        write: Option<Write>,
    ) -> Result<Reached<'f, F>, Status> {
        WriteGate::caller(moment)?;
        let mut info = ParameterInfo::EMPTY;
        let at = Located::find(device.declarations, id, &mut info)?;
        let admitted = WriteGate::judge(moment, &info, track, write)?;
        if let Located::Word(address) = at {
            return Ok(Reached::Word(address, info.range));
        }
        let code = at.value_row(device.stores, admitted.track(), &mut info)?;
        StoredValue::at(device.firmware, code, admitted).map(Reached::Stored)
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
