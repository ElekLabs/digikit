//! `ProjectService` as the `Provider` of the service file: start, stop, the pass of the last tick phase and the state a reload carries.
use super::{Host, ProjectService, CARRY_MAX, CARRY_VERSION};
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{Provider, State, Status, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::{E_BUSY, E_MISSING};

impl<C: CoreApi, H: Host> Provider<C> for ProjectService<H> {
    /// The state is made where it lives: all-zero bytes are the initial state (`Host`'s contract, and `ProjectService::new` is zero: `tests/state.rs` checks it), so this is one fill
    /// and no copy of the engine's buffers through the stack. Then the handles open and the settings overlay is set, as `setup` of the file did.
    fn start_in(core: &C, slot: &mut MaybeUninit<ProjectService<H>>) -> Result<(), Status> {
        // SAFETY: every field is valid as zero bytes (see above); nothing in it needs a drop before `open` ran.
        let project = unsafe {
            slot.as_mut_ptr().write_bytes(0, 1);
            &mut *slot.as_mut_ptr()
        };
        project.host.open()?;
        // SAFETY: the table is a static of the file; `stop` takes it away.
        unsafe { core.settings_overlay_set(H::overlay()) };
        Ok(())
    }

    /// Not while a stage runs, a store job is posted or the hooks' work waits in the queue: the runtime asks again until the tick has finished it.
    fn can_stop(&self, _core: &C) -> Result<(), Status> {
        if self.can_carry() {
            Ok(())
        } else {
            Err(E_BUSY)
        }
    }

    /// Never: it is the provider of the settings of projects, for modules that declare no need of it, and it keeps the project's data with every stock save.
    fn can_leave(&self, _core: &C) -> bool {
        false
    }

    /// The file's `fini`: the runtime holds no table of this file after it.
    fn stop(&mut self, core: &C) {
        // SAFETY: null takes the table away.
        unsafe { core.settings_overlay_set(core::ptr::null()) };
    }
}

/// The service's work of the UI pass. It runs in the last service phase, after the files tick and before the settings tick: the project's writes and the settings overlay follow the module
/// files of the same pass. (Before the `Tick` part the file's module-record tick did this in the modules phase.)
impl<C: CoreApi, H: Host> Ticker<C> for ProjectService<H> {
    fn tick(&mut self, _core: &C, phase: u32) {
        if phase == tick_phase::LAST {
            self.pass();
        }
    }
}

/// The state of a reload of the file: the engine's (`ProjectService::export_state`) and the hooks' record, which is outside the engine and final when the runtime exports (the old
/// copy's hooks are restored by then).
impl<C: CoreApi, H: Host> State<C> for ProjectService<H> {
    const VERSION: u16 = CARRY_VERSION;
    const ACCEPTS_FROM: u16 = CARRY_VERSION;

    fn export_max(&self, _: &C) -> usize {
        CARRY_MAX
    }

    fn export(&mut self, _: &C, out: &mut [u8]) -> usize {
        self.export_state(out)
    }

    /// Takes the carried bytes; `None` (or bytes of another layout that the runtime let through) starts named and unbound: module writes go to the settings record only.
    fn import(&mut self, _: &C, from: Option<&[u8]>) -> Result<(), Status> {
        // A live job that takes no carry (a first start, or a carry the checks refused) finds the project that is current already, and the stock setter is not called for it:
        // without the slot byte the service would run unbound (a first save would look like a save-as). The start fails then (the loader reports a start failure and rolls back).
        // A carry that is taken, and a start at the boot (it waits for the setter), need no read.
        let taken = self.import_state(from);
        if !taken && self.host.live_job().phase != 0 && !self.host.slot_readable() {
            return Err(E_MISSING);
        }
        Ok(())
    }
}
