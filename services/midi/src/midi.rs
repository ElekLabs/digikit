//! [`Midi`]: the service's shell, its state in the UI task, its start and stop and its tick. The tick loads the mappings once and keeps their slots live
//! (`refresh.rs`). The actions that were asked for run outside the owner (`fire.rs`). The MIDI task never comes here: it has its
//! [`Receiver`](crate::receive::Receiver).
use crate::control_word::ControlWord;
use crate::held_keys::HeldKeys;
use crate::learn::Learn;
use crate::mappings::Mappings;
use crate::panel::Panel;
use crate::stock_call::{Firmware, StockCall};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{Provider, Status, Step, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
use dkrt_sdk::{E_BUSY, E_RUNTIME};
use dkrt_svc_device_knob_rows::StockRow;

use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

pub(crate) mod actions;
pub(crate) mod bind;
pub(crate) mod calls;
pub(crate) mod fire;
mod knob;
mod learn;
pub(crate) mod list;
mod refresh;

/// The service file's part: its two statics, which the MIDI task shares, and the firmware.
pub trait Host: Firmware + Panel + Default {
    fn mappings(&self) -> &'static Mappings;
    fn calls(&self) -> &'static StockCall;
    /// The word in which the MIDI task gives LEARN the control that came.
    fn word(&self) -> &'static ControlWord;
    /// The address of the file's key routine, for the table `key_subscribers`.
    fn key_routine(&self) -> u32;
    /// The module parameter after `p` (all zero: the first); false after the last.
    fn next_parameter(&self, p: &mut TargetId) -> bool;
    /// For a setting of a module (a parameter on no track) its label in `label`, and true; `label` may be changed also on false.
    fn setting(&self, p: TargetId, label: &mut [u8; ACTION_LABEL_BYTES]) -> bool;
    /// The stock parameter row of `code`, `None` for no stock row, or an image without the parameter table.
    fn stock_row<C: CoreApi>(&self, core: &C, code: u32) -> Option<&StockRow>;
}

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
