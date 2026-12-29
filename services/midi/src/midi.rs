//! [`Midi`]: the service's shell, its state in the UI task. The tick loads the mappings once and makes their slots live: it looks up the code of each knob and takes it
//! away again when a module comes or goes or a track's machine changes. The MIDI task never comes here; it reads [`Mappings`] through [`Route`](crate::route::Route).
use crate::held_keys::{HeldKeys, Press};
use crate::learn::{Learn, LearnState, Stage, BLINK_TICKS};
use crate::mappings::{Mapping, Mappings, ANY_MACHINE, MODULE, SLOTS, STOCK};
use crate::panel::Panel;
use crate::stock_call::{limits, Firmware, StockCall};
use crate::stock_knob::{self, StockRow};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::{Provider, Status, Step, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::{E_BUSY, E_RUNTIME};

use self::calls::{on_ui_task, ANY_SLOT};
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

pub(crate) mod calls;
mod knob;

/// The service file's part: its two statics, which the MIDI task shares, and the firmware.
pub trait Host: Firmware + Panel + Default {
    fn mappings(&self) -> &'static Mappings;
    fn calls(&self) -> &'static StockCall;
    /// The stock parameter row of `code`, `None` for no stock row, or an image without the parameter table.
    fn stock_row<C: CoreApi>(&self, core: &C, code: u32) -> Option<&StockRow>;
}

/// The phase of the live job while it runs (`dk_live_state`).
const JOB_RUNS: u32 = 1;
/// The track numbers of any device: up to 16 tracks with a sound and the FX track.
const TRACKS: usize = 17;

pub struct Midi<H: Host> {
    pub(crate) host: H,
    /// What `load` answered; `E_AGAIN` until the store has.
    stored: Status,
    pub(crate) revision: u32,
    /// The live job seen last, and the machine type of each track with a mapping: a change of either means the codes are looked up again.
    serial: u32,
    machines: [u8; TRACKS],
    pub(crate) stale: bool,
    learn: Learn,
    keys: HeldKeys,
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
            machines: [0; TRACKS],
            stale: true,
            learn: Learn::new(),
            keys: HeldKeys::new(),
        }
    }

    /// [`new`](Midi::new) where the owner lives: zero bytes, then the values that are not zero there. A whole owner that is written from the stack brings `memcpy` into
    /// the service file.
    fn new_in(host: H, slot: &mut MaybeUninit<Midi<H>>) -> &mut Midi<H> {
        let at = slot.as_mut_ptr();
        // SAFETY: zero bytes are a value of every field that is not written here (numbers, an empty array, `false`), and the others are
        // written whole before the owner is read
        unsafe {
            at.write_bytes(0, 1);
            addr_of_mut!((*at).host).write(host);
            addr_of_mut!((*at).stored).write(NOT_LOADED);
            addr_of_mut!((*at).stale).write(true);
            addr_of_mut!((*at).learn).write(Learn::new());
            slot.assume_init_mut()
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
            self.stale = true;
            self.revision += 1;
        }
        match self.stored {
            0 => Ok(()),
            status => Err(status),
        }
    }

    /// Turn LEARN on; while it is on this changes nothing.
    pub fn learn_start<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        self.open(core)?;
        if self.learn.start(self.host.now()) {
            // a NO that is down began before LEARN
            self.keys.drop_tap();
        }
        Ok(())
    }

    /// Turn LEARN off; while it is off this changes nothing.
    pub fn learn_stop<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        on_ui_task(core)?;
        self.learn.stop();
        self.host.word().disarm();
        Ok(())
    }

    pub fn learn_state<C: CoreApi>(&self, core: &C) -> Result<&LearnState, Status> {
        on_ui_task(core)?;
        Ok(self.learn.state())
    }

    /// One key event of the panel, in the UI task. True to take it: a new press of a data knob while LEARN is on.
    pub fn learn_key<C: CoreApi>(&mut self, core: &C, code: u32, flags: u32) -> bool {
        let Some(ids) = self.host.keys(core) else {
            return false;
        };
        let press = self.keys.event(ids, code, flags);
        if self.learn.stage() == Stage::Off {
            return false;
        }
        match press {
            Press::Other => false,
            // the event goes on: stock may have it too
            Press::No => {
                self.learn.stop();
                self.host.word().disarm();
                false
            }
            Press::Knob(n) => {
                let knob = match self.open(core) {
                    Ok(limits) => self.knob(core, limits, n),
                    Err(status) => Err(status),
                };
                // a control that came for the knob before is dropped
                if knob.is_ok() {
                    self.host.word().arm();
                } else {
                    self.host.word().disarm();
                }
                self.learn.select(knob, self.host.now());
                true
            }
        }
    }

    /// Once per UI pass: the control that the MIDI task caught, the time-out and the light.
    fn learn_tick<C: CoreApi>(&mut self, core: &C) {
        if self.learn.stage() == Stage::Off {
            return;
        }
        let now = self.host.now();
        if let Some((channel, number)) = self.host.word().take() {
            if self.learn.take(channel, number, now) {
                let mapping = self.learn.state().mapping;
                let slot = self.save(core, &mapping, ANY_SLOT);
                self.learn.saved(slot);
            }
        }
        if self.learn.tick(now) {
            self.host.light(core, BLINK_TICKS);
        } else if self.learn.stage() == Stage::Off {
            self.host.word().disarm();
        }
    }

    /// The live word of `m`, a [valid](Mapping::valid) record, as things are now; 0 when its knob is not there: the message then goes to the firmware.
    fn find<C: CoreApi>(&self, core: &C, m: &Mapping, limits: &TrackLimits) -> u16 {
        match m.target_kind() {
            STOCK => match self.host.stock_row(core, u32::from(m.code)) {
                Some(row)
                    if stock_knob::is_knob(row) && stock_knob::check(row) == m.param.module.0 =>
                {
                    Mappings::word(
                        u32::from(m.code),
                        stock_knob::machine(row, limits.stock_machine_types),
                    )
                }
                _ => 0,
            },
            MODULE => {
                let code = core.parameter_code(m.param, m.track());
                if code < 0 {
                    return 0;
                }
                let machine = core.track_type(m.track());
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
        let Some(limits) = limits(core.device_id()) else {
            return;
        };
        let mappings = self.host.mappings();
        let resolve = core::mem::replace(&mut self.stale, false) || job.serial != self.serial;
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

impl<C: CoreApi, H: Host> Provider<C> for Midi<H> {
    /// The row of the key routine is the one thing taken: without it the service does not start.
    fn start_in(core: &C, slot: &mut MaybeUninit<Midi<H>>) -> Result<(), Status> {
        let midi = Midi::new_in(H::default(), slot);
        subscribe(core, midi.host.key_routine())
    }

    /// Not while the MIDI task is in the firmware on our stack.
    fn can_stop(&self, _core: &C) -> Result<(), Status> {
        if self.host.calls().busy() {
            Err(E_BUSY)
        } else {
            Ok(())
        }
    }

    /// A module's rows are about to go: the knobs of modules are dead from here until the tick looks them up again, and a call that began before may still be
    /// inside the rows.
    fn let_go(&mut self, _core: &C) -> Step {
        if self.host.mappings().kill_modules() {
            self.revision += 1;
        }
        self.stale = true;
        if self.host.calls().busy() {
            Step::Pending
        } else {
            Step::Done
        }
    }
}

impl<C: CoreApi, H: Host> Ticker<C> for Midi<H> {
    fn tick(&mut self, core: &C, phase: u32) {
        if phase == tick_phase::EARLY {
            self.learn_tick(core);
            self.refresh(core);
        }
    }
}

/// Takes one row of the platform table `key_subscribers` of `core/input` for the key routine at `routine`; the table clears it when the service stops.
fn subscribe<C: CoreApi>(core: &C, routine: u32) -> Result<(), Status> {
    let table = core.table(dkheader::name_hash("key_subscribers"));
    if table < 0 {
        return Err(table);
    }
    let row = core.table_hold_free(
        table as u32,
        dkheader::name_hash("midi"),
        &routine.to_be_bytes(),
    );
    if row < 0 {
        return Err(row);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
