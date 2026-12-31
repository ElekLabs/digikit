//! The calls a module makes (`dk_midi_*`, `<dk/platform/midi.h>`): one check for all of them, then the table.
use super::{Host, Midi};
use crate::mappings::{Mapping, ACTION, ANY_MACHINE, MAX_CODE, SLOTS, STOCK};
use crate::stock_call::limits;
use crate::stock_knob::{self, StockNames, StockRow};
use dkrt_abi::binding::{ActionRow, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::copy;
use dkrt_abi::module_label::{module_label, MODULE_LABEL_BYTES};
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RANGE, E_UNMAPPABLE};

/// `Row::state`: a message of the source sets the knob now; the knob is not there now; this version cannot use the record.
pub const WORKS: u8 = 1;
pub const ABSENT: u8 = 2;
pub const UNKNOWN: u8 = 3;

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

/// One action of a loaded module (`dk_midi_action`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Action {
    pub target: TargetId,
    pub label: [u8; ACTION_LABEL_BYTES],
    pub module: [u8; MODULE_LABEL_BYTES],
}

const _: () = assert!(core::mem::size_of::<Action>() == 64);

/// The actions of the loaded modules from the `first`th on, as the core lists them, at most `out.len()`; the count written. No service state is read.
pub fn actions<C: CoreApi>(core: &C, first: u32, out: &mut [Action]) -> Result<u32, Status> {
    on_ui_task(core)?;
    let mut count = 0;
    let mut row = [ActionRow::EMPTY];
    while let Some(to) = out.get_mut(count) {
        if core.actions(first.saturating_add(count as u32), &mut row)? == 0 {
            break;
        }
        let [action] = &row;
        to.target = action.target;
        // SAFETY: two arrays of the label's size
        unsafe {
            copy(
                to.label.as_mut_ptr(),
                action.label.as_ptr(),
                ACTION_LABEL_BYTES,
            )
        };
        module_label(core, action.owner.id(), &mut to.module);
        count += 1;
    }
    Ok(count as u32)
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

    /// Add a mapping; its slot, or the slot of the one with its source, track and knob ([`Mappings::add`](crate::mappings::Mappings::add)).
    pub fn add<C: CoreApi>(&mut self, core: &C, mapping: &Mapping) -> Result<u32, Status> {
        let (limits, mappings) = (self.open(core)?, self.host.mappings());
        let mut m = *mapping;
        self.bind(core, &mut m, limits)?;
        // SAFETY: the UI task, after `load`
        let slot = unsafe { mappings.add(core, &m, limits) }?;
        self.changed();
        Ok(slot as u32)
    }

    /// Put `mapping` in the place of the row `seen`; only its `slot` and `mapping` count ([`Mappings::change`](crate::mappings::Mappings::change)).
    pub fn change<C: CoreApi>(
        &mut self,
        core: &C,
        seen: &Row,
        mapping: &Mapping,
    ) -> Result<u32, Status> {
        let (limits, mappings) = (self.open(core)?, self.host.mappings());
        let mut m = *mapping;
        self.bind(core, &mut m, limits)?;
        let slot = usize::from(seen.slot);
        // SAFETY: the UI task, after `load`
        let slot = unsafe { mappings.change(core, slot, &seen.mapping, &m, limits) }?;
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
        if !m.kinds_fit() {
            return Err(E_CONTRACT);
        }
        if m.target_kind() != STOCK {
            m.code = 0;
        }
        // by number, before any call into the firmware
        if !m.valid(limits) {
            return Err(E_RANGE);
        }
        // an action has no knob: its module may be away
        if m.target_kind() == ACTION {
            return Ok(());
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

    /// Delete the mapping of the row `seen`; an empty slot stays as it is. Only `slot` and `mapping` of the row count.
    pub fn delete<C: CoreApi>(&mut self, core: &C, seen: &Row) -> Result<(), Status> {
        self.open(core)?;
        let mappings = self.host.mappings();
        // SAFETY: the UI task, after `load`
        unsafe { mappings.delete(core, usize::from(seen.slot), &seen.mapping) }?;
        self.changed();
        Ok(())
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.stale = true;
    }

    /// A number that changes when a row of the list, or the list of actions, can be different.
    pub fn revision(&self) -> u32 {
        self.revision
    }
}
