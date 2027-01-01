//! [`DeviceKnobs`]: the device's own knobs of a sound track, as the parameter directory asks for them (`DeviceKnobStore`). It reads; the directory writes.
use crate::choice::is_choice;
use crate::host::Host;
use crate::knob::{tag, Knob};
use crate::knob_index::{KnobIndex, Rows};
use crate::label::label;
use crate::track_knobs::{KnobFacts, TrackKnobs};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::{
    ParameterInfo, ParameterRange, RowCode, Track, PARAMETER_CHOICE, SCOPE_TRACK,
};
use dkrt_abi::provider::{ConsumerId, DeviceKnobStore, Provider, Status};
use dkrt_sdk::proto::E_SET_NO_PROJECT;
use dkrt_sdk::{E_MISSING, E_NOT_FOUND};
use dkrt_svc_device_knob_rows::{StockRow, NAME_WORD, OWNER_NAME_WORD, SHORT_NAME_WORD};

use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

/// The words of a stock row that are the minimum, the maximum and the default, raw.
const RANGE_WORD: usize = 2;

/// The bytes read of a firmware text.
const TEXT_MAX: usize = 32;

/// The service's owner: the index of the knobs, read once from the table, which does not change.
pub struct DeviceKnobs<H: Host> {
    host: H,
    facts: KnobFacts,
    index: KnobIndex,
}

/// The host's table as the index reads it.
struct Table<'a, H: Host>(&'a H);

impl<H: Host> Rows for Table<'_, H> {
    fn row(&self, code: u32) -> Option<&StockRow> {
        self.0.row(code)
    }
}

impl<H: Host> DeviceKnobs<H> {
    pub const fn new(host: H, facts: KnobFacts) -> DeviceKnobs<H> {
        DeviceKnobs {
            host,
            facts,
            index: KnobIndex::new(),
        }
    }

    /// The host, for the parts of the service file that ask it directly.
    pub fn host(&self) -> &H {
        &self.host
    }

    fn index(&mut self) {
        if self.index.is_empty() {
            let facts = self.facts;
            self.index
                .build(&Table(&self.host), |owner| facts.sound(owner));
        }
    }

    pub(crate) fn on_track<C: CoreApi>(
        &self,
        core: &C,
        track: Track,
    ) -> Result<TrackKnobs, Status> {
        let machine = core.track_type(track.0);
        if machine < 0 {
            return Err(E_SET_NO_PROJECT);
        }
        Ok(TrackKnobs {
            machine,
            filter: self.host.filter_of(core.device_id(), track.0),
        })
    }

    /// The first knob of `track`, from which `dk_param_next` goes on through the knobs of all tracks.
    pub fn first<C: CoreApi>(&mut self, core: &C, track: Track) -> Result<TargetId, Status> {
        self.index();
        let now = self.on_track(core, track)?;
        let table = Table(&self.host);
        let mut after = None;
        while let Some(knob) = self.index.next(after) {
            let row = self.index.code(knob).and_then(|c| table.row(c));
            if row.is_some_and(|row| now.admits(&self.facts, row)) {
                return row
                    .map(|row| TargetId::device(knob.item(row)))
                    .ok_or(E_NOT_FOUND);
            }
            after = Some(knob);
        }
        Err(E_NOT_FOUND)
    }

    /// The code of the knob `item`, which `track` has now (`None`: any track).
    fn find<C: CoreApi>(
        &mut self,
        core: &C,
        item: u32,
        track: Option<Track>,
    ) -> Result<u32, Status> {
        self.index();
        let (knob, saved) = Knob::of_item(item).ok_or(E_NOT_FOUND)?;
        let code = self.index.code(knob).ok_or(E_NOT_FOUND)?;
        let row = self.host.row(code).ok_or(E_NOT_FOUND)?;
        // another row is at the saved name now
        if tag(row) != saved {
            return Err(E_NOT_FOUND);
        }
        if let Some(track) = track {
            if !self.on_track(core, track)?.admits(&self.facts, row) {
                return Err(E_NOT_FOUND);
            }
        }
        Ok(code)
    }

    fn text(&self, address: u32, out: &mut [u8; TEXT_MAX]) -> usize {
        self.host.text(address, out)
    }

    fn describe(&self, row: &StockRow, info: &mut ParameterInfo) {
        let (mut owner, mut name, mut short) = ([0; TEXT_MAX], [0; TEXT_MAX], [0; TEXT_MAX]);
        let owner_len = self.text(row[OWNER_NAME_WORD], &mut owner);
        let name_len = self.text(row[NAME_WORD], &mut name);
        let short_len = self.text(row[SHORT_NAME_WORD], &mut short);
        *info = ParameterInfo::EMPTY;
        label(&owner[..owner_len], &name[..name_len], &mut info.label);
        label(&[], &short[..short_len], &mut info.short_label);
        info.range = ParameterRange {
            min: row[RANGE_WORD] as i32,
            max: row[RANGE_WORD + 1] as i32,
            def: row[RANGE_WORD + 2] as i32,
        };
        info.scope = SCOPE_TRACK;
    }
}

/// Nothing is taken and nothing is given: the service only reads.
impl<C: CoreApi, H: Host> Provider<C> for DeviceKnobs<H> {
    fn start_in(core: &C, slot: &mut MaybeUninit<DeviceKnobs<H>>) -> Result<(), Status> {
        let facts = H::facts(core.device_id()).ok_or(E_MISSING)?;
        let at = slot.as_mut_ptr();
        // SAFETY: zero bytes are an empty index, and the other fields are written whole. A whole owner from the stack would bring `memcpy` into the file
        unsafe {
            addr_of_mut!((*at).index).write_bytes(0, 1);
            addr_of_mut!((*at).host).write(H::start(core));
            addr_of_mut!((*at).facts).write(facts);
        }
        Ok(())
    }

    fn detach(&mut self, _: &C, _: ConsumerId) {}

    fn stop(&mut self, _: &C) {}
}

impl<C: CoreApi, H: Host> DeviceKnobStore<C> for DeviceKnobs<H> {
    fn next(&mut self, _: &C, after: Option<u32>) -> Result<u32, Status> {
        self.index();
        let after = match after {
            None => None,
            Some(item) => Some(Knob::of_item(item).ok_or(E_NOT_FOUND)?.0),
        };
        let table = Table(&self.host);
        let next = self.index.next(after).ok_or(E_NOT_FOUND)?;
        let row = self.index.code(next).and_then(|c| table.row(c));
        Ok(next.item(row.ok_or(E_NOT_FOUND)?))
    }

    fn knob(
        &mut self,
        core: &C,
        item: u32,
        track: Option<Track>,
        info: &mut ParameterInfo,
    ) -> Result<RowCode, Status> {
        let code = self.find(core, item, track)?;
        let row = self.host.row(code).ok_or(E_NOT_FOUND)?;
        self.describe(row, info);
        if is_choice(self.host.turns_in_steps(code), &info.range) {
            info.flags |= PARAMETER_CHOICE;
        }
        Ok(RowCode(code))
    }

    fn code(&mut self, core: &C, item: u32, track: Option<Track>) -> Result<RowCode, Status> {
        self.find(core, item, track).map(RowCode)
    }
}

#[cfg(test)]
mod tests;
