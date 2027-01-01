//! Keeping the slots live, once per UI pass: the code of each knob and whether each action's module is there. It looks again when a module comes or goes or a
//! track's machine changes.
use super::{Host, Midi};
use crate::mappings::{Mapping, Mappings, ACTION, ANY_MACHINE, MODULE, SLOTS, STOCK};
use crate::stock_call::limits;
use dkrt_abi::binding::ActionInfo;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
use dkrt_sdk::OK;
use dkrt_svc_device_knob_rows as knob_rows;

/// The phase of the live job while it runs (`dk_live_state`).
const JOB_RUNS: u32 = 1;
impl<H: Host> Midi<H> {
    /// The live word of `m`, a [valid](Mapping::valid) record, as things are now; 0 when its knob is not there: the message then goes to the firmware.
    fn find<C: CoreApi>(&self, core: &C, m: &Mapping, limits: &TrackLimits) -> u16 {
        match m.target_kind() {
            STOCK => match self.host.stock_row(core, u32::from(m.code)) {
                Some(row)
                    if knob_rows::is_knob(row) && knob_rows::check(row) == m.param.module.0 =>
                {
                    Mappings::word(
                        u32::from(m.code),
                        knob_rows::machine(row, limits.stock_machine_types).unwrap_or(ANY_MACHINE),
                    )
                }
                _ => 0,
            },
            MODULE => {
                let code = core.parameter_code(m.param, m.track());
                if code < 0 {
                    let mut label = [0; ACTION_LABEL_BYTES];
                    return if self.host.setting(m.param, &mut label) {
                        Mappings::word(0, ANY_MACHINE)
                    } else {
                        0
                    };
                }
                let machine = core.track_type(m.track());
                let machine = if (0..i32::from(ANY_MACHINE)).contains(&machine) {
                    machine as u8
                } else {
                    ANY_MACHINE
                };
                Mappings::word(code as u32, machine)
            }
            // any word but 0: an action has no code
            ACTION => {
                let mut info = ActionInfo::EMPTY;
                if core.action(m.param, &mut info) == OK {
                    Mappings::word(0, ANY_MACHINE)
                } else {
                    0
                }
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
        let Some(limits) = limits(core.device_id()) else {
            return;
        };
        let mappings = self.host.mappings();
        let changed = job.serial != self.serial;
        // modules came or went: their actions too
        self.revision += u32::from(changed);
        let resolve = core::mem::replace(&mut self.stale, false) || changed;
        let mut moved = false;
        let mut slot = 0;
        while slot < SLOTS {
            let m = mappings.record(slot);
            // no number of a record from the store reaches the firmware before this
            let valid = m.valid(limits);
            if valid {
                let machine = core.track_type(m.track()) as u8;
                if let Some(seen) = self.machines.get_mut(m.track() as usize) {
                    moved |= *seen != machine;
                    *seen = machine;
                }
            }
            if resolve {
                let word = if valid { self.find(core, m, limits) } else { 0 };
                if (word != 0) != (mappings.live(slot) != 0) {
                    self.revision += 1;
                }
                mappings.set_live(slot, word);
            }
            slot += 1;
        }
        // a track has another machine: the list can be different, and the codes are looked up again in the next pass
        if moved {
            self.revision += 1;
            self.stale |= !resolve;
        }
        self.serial = job.serial;
    }
}
