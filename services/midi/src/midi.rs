//! [`Midi`]: the service's shell, its state in the UI task. The tick loads the mappings once and makes their slots live: it looks up the code of each knob and takes it
//! away again when a module comes or goes or a track's machine changes. The MIDI task never comes here; it reads [`Mappings`] through [`Route`](crate::route::Route).
use crate::mappings::{Mapping, Mappings, ANY_MACHINE, MODULE, STOCK};
use crate::stock_call::{Firmware, StockCall};
use crate::stock_knob::{self, StockRow};
use core::cell::Cell;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{Provider, Status, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::{E_BUSY, E_RUNTIME};

pub(crate) mod calls;

/// The service file's part: its two statics, which the MIDI task shares, and the firmware.
pub trait Host: Firmware + Default {
    fn mappings(&self) -> &'static Mappings;
    fn calls(&self) -> &'static StockCall;
    /// The stock parameter row of `code`, `None` for no stock row, or an image without the parameter table.
    fn stock_row<C: CoreApi>(&self, core: &C, code: u32) -> Option<&StockRow>;
}

/// The phase of the live job while it runs (`dk_live_state`).
const JOB_RUNS: u32 = 1;

pub struct Midi<H: Host> {
    pub(crate) host: H,
    /// What `load` answered; `E_AGAIN` until the store has.
    stored: Status,
    pub(crate) revision: u32,
    /// The live job seen last, and the machine types of the tracks that module knobs are on: a change of either means the codes are looked up again.
    serial: u32,
    machines: u32,
    pub(crate) stale: Cell<bool>,
}

/// `Midi::stored` before the store has answered.
const NOT_LOADED: Status = 1;

impl<H: Host> Midi<H> {
    pub fn new(host: H) -> Midi<H> {
        Midi {
            host,
            stored: NOT_LOADED,
            revision: 0,
            serial: 0,
            machines: 0,
            stale: Cell::new(true),
        }
    }

    /// Load the mappings, once. `E_RUNTIME`: the store holds a later version, which stays; any other error: the store did not answer yet.
    pub(crate) fn load<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        if self.stored == NOT_LOADED {
            // SAFETY: the UI task
            let loaded = unsafe { self.host.mappings().load(core) };
            self.stored = match loaded {
                Ok(()) => 0,
                Err(E_RUNTIME) => E_RUNTIME,
                Err(status) => return Err(status),
            };
            self.stale.set(true);
            self.revision += 1;
        }
        match self.stored {
            0 => Ok(()),
            status => Err(status),
        }
    }

    /// The live word of `m` as things are now; 0 when its knob is not there: the message then goes to the firmware.
    fn find<C: CoreApi>(&self, core: &C, m: &Mapping, stock_types: u32) -> u16 {
        match m.target {
            STOCK => match self.host.stock_row(core, u32::from(m.code)) {
                Some(row)
                    if stock_knob::is_knob(row) && stock_knob::check(row) == m.param.module.0 =>
                {
                    Mappings::word(u32::from(m.code), stock_knob::machine(row, stock_types))
                }
                _ => 0,
            },
            MODULE => {
                let code = core.parameter_code(m.param, u32::from(m.track));
                if code < 0 {
                    return 0;
                }
                let machine = core.track_type(u32::from(m.track));
                let machine = if (0..i32::from(ANY_MACHINE)).contains(&machine) {
                    machine as u8
                } else {
                    ANY_MACHINE
                };
                Mappings::word(code as u32, machine)
            }
            _ => 0,
        }
    }

    /// Once per UI pass.
    pub fn refresh<C: CoreApi>(&mut self, core: &C) {
        if self.load(core).is_err() {
            return;
        }
        // SAFETY: the UI task runs the tick
        let job = unsafe { core.live_state() };
        // while a module comes or goes, its slots stay dead
        if job.phase == JOB_RUNS {
            return;
        }
        let resolve = self.stale.replace(false) || job.serial != self.serial;
        let mappings = self.host.mappings();
        let stock_types = stock_knob::stock_types(core.device_id());
        let mut machines = 0u32;
        for slot in 0..mappings.top() {
            let m = mappings.record(slot);
            if m.target == MODULE {
                machines = machines.rotate_left(7) ^ core.track_type(u32::from(m.track)) as u32;
            }
            if resolve {
                mappings.set_live(slot, self.find(core, m, stock_types));
            }
        }
        // a track has another machine: look again in the next pass
        if !resolve && machines != self.machines {
            self.stale.set(true);
        }
        (self.serial, self.machines) = (job.serial, machines);
    }
}

impl<C: CoreApi, H: Host> Provider<C> for Midi<H> {
    fn start_in(_core: &C, slot: &mut core::mem::MaybeUninit<Midi<H>>) -> Result<(), Status> {
        slot.write(Midi::new(H::default()));
        Ok(())
    }

    /// Not while the MIDI task is in the firmware on our stack.
    fn can_stop(&self, _core: &C) -> Result<(), Status> {
        if self.host.calls().busy() {
            Err(E_BUSY)
        } else {
            Ok(())
        }
    }

    /// Asked before a module goes, and by the core once more on every way out right before the module's rows go: the knobs of modules are dead from here until the
    /// tick looks them up again, also when the answer is "not yet".
    fn can_detach(&self, core: &C) -> Result<(), Status> {
        self.host.mappings().kill_modules();
        self.stale.set(true);
        self.can_stop(core)
    }
}

impl<C: CoreApi, H: Host> Ticker<C> for Midi<H> {
    fn tick(&mut self, core: &C, phase: u32) {
        if phase == tick_phase::EARLY {
            self.refresh(core);
        }
    }
}

#[cfg(test)]
mod tests;
