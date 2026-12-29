//! The calls a module makes (`dk_midi_*`, `<dk/platform/midi.h>`): one check for all of them, then the table.
use super::{Host, Midi};
use crate::mappings::{Mapping, ANY_MACHINE, CC, MAX_CODE, MODULE, SLOTS, STOCK};
use crate::stock_call::limits;
use crate::stock_knob::{self, StockNames, StockRow};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RANGE, E_UNMAPPABLE};

/// `Row::state`: a message of the source sets the knob now; the knob is not there now; this version cannot use the record.
pub const WORKS: u8 = 1;
pub const ABSENT: u8 = 2;
pub const UNKNOWN: u8 = 3;
/// The slot of `save` that means: the slot of the same source, track and knob, else any empty one.
pub const ANY_SLOT: u32 = u32::MAX;

/// One used slot as `list` gives it (`dk_midi_row`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Row {
    pub mapping: Mapping,
    pub slot: u8,
    pub state: u8,
    pub reserved: u16,
}

const _: () = assert!(core::mem::size_of::<Row>() == 20);

/// The check of the UI task: the core's lists refuse every other one.
pub fn on_ui_task<C: CoreApi>(core: &C) -> Result<(), Status> {
    core.actions(0, &mut []).map(|_| ())
}

/// The row of the stock knob of `m`. `E_UNMAPPABLE`: no knob at its code, or a mapping that was made for another knob at this code.
fn knob_row<'a, H: Host, C: CoreApi>(
    host: &'a H,
    core: &C,
    m: &Mapping,
) -> Result<&'a StockRow, Status> {
    match host.stock_row(core, u32::from(m.code)) {
        Some(row)
            if stock_knob::is_knob(row)
                && (m.param == TargetId::new(0, 0)
                    || m.param == TargetId::new(stock_knob::check(row), 0)) =>
        {
            Ok(row)
        }
        _ => Err(E_UNMAPPABLE),
    }
}

/// The names of the stock knob of `m`; no service state is read. `E_CONTRACT`: not a stock knob, for which the caller asks `dk_param_info` itself. `E_UNMAPPABLE`
/// as [`knob_row`].
pub fn stock_names<H: Host, C: CoreApi>(
    host: &H,
    core: &C,
    m: &Mapping,
) -> Result<StockNames, Status> {
    if m.target_kind() != STOCK {
        return Err(E_CONTRACT);
    }
    knob_row(host, core, m).map(stock_knob::names)
}

impl<H: Host> Midi<H> {
    /// What every call checks first: the UI task, mappings loaded and ours, and a device with known tracks.
    pub(crate) fn open<C: CoreApi>(&mut self, core: &C) -> Result<&'static TrackLimits, Status> {
        on_ui_task(core)?;
        self.load(core)?;
        limits(core.device_id()).ok_or(E_RANGE)
    }

    /// The used slots from slot `first` on, at most `out.len()`; the count written.
    pub fn list<C: CoreApi>(
        &mut self,
        core: &C,
        first: u32,
        out: &mut [Row],
    ) -> Result<u32, Status> {
        let (limits, mappings) = (self.open(core)?, self.host.mappings());
        let mut count = 0;
        let mut next = first.min(SLOTS as u32) as usize;
        while next < SLOTS {
            let slot = next;
            next += 1;
            let mapping = *mappings.record(slot);
            if mapping.is_empty() {
                continue;
            }
            let Some(to) = out.get_mut(count) else {
                break;
            };
            let live = mappings.live(slot);
            let machine = live as u8 & ANY_MACHINE;
            let state = if !mapping.valid(limits) {
                UNKNOWN
            } else if live != 0
                && (machine == ANY_MACHINE
                    || core.track_type(mapping.track()) == i32::from(machine))
            {
                WORKS
            } else {
                ABSENT
            };
            *to = Row {
                mapping,
                slot: slot as u8,
                state,
                reserved: 0,
            };
            count += 1;
        }
        Ok(count as u32)
    }

    /// Save a mapping in `slot`, or with [`ANY_SLOT`] where it belongs; its slot.
    pub fn save<C: CoreApi>(
        &mut self,
        core: &C,
        mapping: &Mapping,
        slot: u32,
    ) -> Result<u32, Status> {
        let (limits, mappings) = (self.open(core)?, self.host.mappings());
        let mut m = *mapping;
        let at = match slot {
            ANY_SLOT => SLOTS,
            slot if (slot as usize) < SLOTS => slot as usize,
            _ => return Err(E_RANGE),
        };
        self.bind(core, &mut m, limits)?;
        // SAFETY: the UI task, after `load`
        let slot = unsafe { mappings.save(core, at, &m, limits) }?;
        self.changed();
        Ok(slot as u32)
    }

    /// The one rule of what can be mapped, for a save and for a LEARN press. It completes `m` (the check of a stock knob, no code for a module's).
    pub(crate) fn bind<C: CoreApi>(
        &self,
        core: &C,
        m: &mut Mapping,
        limits: &TrackLimits,
    ) -> Result<(), Status> {
        if m.source_kind() != CC || !matches!(m.target_kind(), STOCK | MODULE) {
            return Err(E_CONTRACT);
        }
        if m.target_kind() == MODULE {
            m.code = 0;
        }
        // by number, before any call into the firmware
        if !m.valid(limits) {
            return Err(E_RANGE);
        }
        let track = m.track();
        // the code of the knob if it is there now, to see that a mapping of it can act
        let code = if m.target_kind() == STOCK {
            let row = knob_row(&self.host, core, m)?;
            m.param = TargetId::new(stock_knob::check(row), 0);
            i32::from(m.code)
        } else {
            core.parameter_code(m.param, track)
        };
        if code >= 0 {
            if code as u32 > MAX_CODE {
                return Err(E_UNMAPPABLE);
            }
            if !self
                .host
                .parameter_set(code as u32, track)?
                .1
                .admits(limits, track)
            {
                return Err(E_RANGE);
            }
        } else if code != E_NOT_FOUND {
            // a module knob that is not there is saved: its module may be away, or the track has another machine
            return Err(code);
        }
        Ok(())
    }

    /// Delete the mapping in `slot`; an empty slot stays as it is.
    pub fn delete<C: CoreApi>(&mut self, core: &C, slot: u32) -> Result<(), Status> {
        self.open(core)?;
        let mappings = self.host.mappings();
        if slot as usize >= SLOTS {
            return Err(E_RANGE);
        }
        // SAFETY: the UI task, after `load`
        unsafe { mappings.delete(core, slot as usize) }?;
        self.changed();
        Ok(())
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.stale = true;
    }

    /// A number that changes when a row of the list can be different.
    pub fn revision(&self) -> u32 {
        self.revision
    }
}
