//! The encoder click on a machine page: the key and turn entries and the click queue (docs/design/machine-page-click.md).
//!
//! A machine module gives a parameter a click action (`on_click` of its parameter table). It becomes an ACTION record of the `register` section; `apply` keeps the action
//! per parameter row (`set`). The service file's hooks at the machine page's key and turn handlers (`dks/src/hooks-click.s`) enter `dks_page_key` and `dks_page_turn`
//! (`dks/src/fw.rs`), which call `page_key` and `page_turn` with the core and the firmware page; the click runs on the next UI pass.
//! Ordinary PARAM turns and all keys continue through the stock handler. An opt-in native page's LOCAL/unused turn returns one to consume it.
//!
//! A click is a press of an encoder's key (codes 0x29 to 0x30) and its release with no turn in between. Press and turn is the stock coarse step
//! and never a click. The parameter under the encoder comes from the page itself (vtable slot 47 of the view, the call the stock list-opener
//! uses): the dispatch is by parameter row, so it does not depend on the device's knob layout. The callback runs from the UI loop pass
//! that follows the release (`tick`), in the UI task, through the core as the module: `void fn(void *arg, u32 track, i32 value)`, where `value` is what the page shows
//! for the clicked parameter at that pass.
//!
//! Without any action or native page, the hooks return after their armed checks.
use super::parameter_access::{self, Ctx, Held};
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::fw::Fw;
use dkrt_abi::module_callback::ModuleInstance;
use dkrt_sdk::limits;

mod action;
mod detector;
#[cfg(test)]
mod tests;

pub use action::{find, resolve};
pub use detector::*;

/// The page's track reference (`view + 0x74`, the argument of `cf.page.fn.view_track`).
const VIEW_TRACK_REF: usize = 0x74;

/// A click waiting for the next UI pass: the callback (0: none), the track, the clicked view and the clicked parameter code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub callback: u32,
    pub track: u32,
    pub view: usize,
    pub code: u32,
}
/// The action of one parameter row: a module's `dk_param_click_fn`, `void fn(void *arg, u32 track, i32 value)`, the argument it was registered with and the module whose code it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClickAction {
    pub module: ModuleInstance,
    /// The address of the function (never 0).
    pub callback: u32,
    pub arg: u32,
}

/// A click taken from the queue (`ClickQueue::take_click`): what the file runs outside the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Click {
    action: ClickAction,
    track: u32,
    /// The clicked view and parameter code: what the page's value is read from.
    view: usize,
    code: u32,
}

impl Click {
    /// The raw value (unit * 256, a halfword) that the clicked page shows for the parameter: with a step key held on a locked step the lock's, else the track's. A
    /// firmware call: run it outside the owner.
    pub fn shown(&self, fw: &impl Fw) -> i32 {
        i32::from(fw.page_value(self.view, self.code) as i16)
    }

    /// Call the module's action through the core, as that module: nothing runs when the module is gone.
    ///
    /// # Safety
    /// Task context only. Run it outside the owner.
    pub unsafe fn run<C: CoreApi>(self, core: &C, value: i32) {
        let word = |v: u32| core::ptr::without_provenance::<u8>(v as usize);
        let ClickAction {
            module,
            callback,
            arg,
        } = self.action;
        let args = [word(arg), word(self.track), word(value as u32)];
        module.call_args(core, word(callback).cast(), &args);
    }
}

const NO_CLICK: Pending = Pending {
    callback: 0,
    track: 0,
    view: 0,
    code: 0,
};

/// The state of the page's clicks, in the owner: the detector, the action and argument of each parameter row, the click that waits for the next pass and the flow that
/// `param_get` and `param_set` may serve.
pub struct ClickQueue {
    det: Detector,
    /// The address of each row's action (0: none): what a click is matched against.
    actions: [u32; limits::PARAM_ROWS],
    /// The module and the argument of each row's action.
    calls: [(ModuleInstance, u32); limits::PARAM_ROWS],
    /// The number of parameter rows that have an action: 0 keeps both hooks at one test.
    armed: u32,
    pending: Pending,
    /// The click flow that `param_get` and `param_set` may serve: from the callback until the page gets input again.
    held: Held,
}

impl Default for ClickQueue {
    fn default() -> ClickQueue {
        ClickQueue::new()
    }
}

impl ClickQueue {
    pub const fn new() -> ClickQueue {
        ClickQueue {
            det: Detector::new(),
            actions: [0; limits::PARAM_ROWS],
            calls: [(ModuleInstance::NONE, 0); limits::PARAM_ROWS],
            armed: 0,
            pending: NO_CLICK,
            held: Held::new(),
        }
    }

    /// Take the click id of encoder 0 alone (the tests that bind an id of their own).
    pub fn bind_encoders(&mut self, first: u32) {
        self.det.bind(first);
    }

    /// Resolve the click id of encoder 0 once, at the service start, from the machines service's device table (`service_device`; 0: the device has none, so no click).
    pub fn bind_device<C: CoreApi>(&mut self, core: &C) {
        self.bind_encoders(crate::device::service_device::ServiceDevice::first_encoder(
            core.device_id(),
        ));
    }

    /// The resolved click id of encoder 0.
    pub fn first_encoder(&self) -> u32 {
        self.det.first()
    }

    /// Set or clear (`None`) the action of parameter row `k` (a row of core/rows). Called by `apply` and `remove`.
    pub fn set(&mut self, k: usize, action: Option<ClickAction>) {
        if k >= limits::PARAM_ROWS {
            return;
        }
        let old = self.actions[k];
        let addr = action.map_or(0, |a| a.callback);
        self.actions[k] = addr;
        self.calls[k] = action.map_or((ModuleInstance::NONE, 0), |a| (a.module, a.arg));
        let mut n = 0;
        let mut i = 0;
        while i < limits::PARAM_ROWS {
            if self.actions[i] != 0 {
                n += 1;
            }
            i += 1;
        }
        // SAFETY: a field of the owner; the volatile write keeps the hooks' reads honest
        unsafe { write_volatile(addr_of_mut!(self.armed), n) };
        // a click of an unloaded module must not run
        if addr == 0 && old != 0 {
            if self.pending.callback == old {
                self.pending = NO_CLICK;
            }
            self.held.input(); // the module that owns the flow is going away
        }
    }

    /// Whether any parameter row has an action.
    fn is_armed(&self) -> bool {
        // SAFETY: as in `set`
        unsafe { read_volatile(addr_of!(self.armed)) != 0 }
    }

    /// First half of the key hook: the detector. `Some(encoder)` is a click. The code of the encoder is asked of the page by the caller, outside the owner: the page's code hook
    /// (`dks_native_code`) enters the owner to look up a native page, and inside this call it would be refused and the click would map to the stock code.
    pub unsafe fn key_click(&mut self, view: *const u8, ev: *const u8) -> Option<u32> {
        if !self.is_armed() {
            return None;
        }
        self.held.input();
        self.det.key(view as usize, word(ev, 0xc), word(ev, 0x10))
    }

    /// The page's track reference of `view`: the argument of the firmware's `view_track`, which the caller calls outside the owner (it is a firmware call).
    pub unsafe fn track_ref(view: *const u8) -> usize {
        word(view, VIEW_TRACK_REF) as usize
    }

    /// Second half: queue the action of parameter `code`, the code `view` maps the clicked encoder to, if it has one. `track` is the page's track (`view_track` of
    /// [`ClickQueue::track_ref`], asked of the firmware outside the owner).
    pub unsafe fn queue_click<C: CoreApi>(
        &mut self,
        core: &C,
        view: *const u8,
        code: i32,
        track: u32,
    ) {
        let first = crate::registry::param_first(core);
        if let Some((callback, track)) = resolve(&self.actions, first, code, track) {
            self.pending = Pending {
                callback,
                track,
                view: view as usize,
                code: code as u32,
            };
        }
    }

    /// Hook at the entry of the page's turn handler (stack: view, event): every page turn ends the click flow, including LOCAL and unused custom encoders. Bookkeeping must
    /// precede the consumed return: press A, turn an unused D, release A must never become an SMP click. The native handler (`native_page::turn`) runs after it, outside
    /// the owner.
    pub unsafe fn page_turn_input(&mut self, view: *const u8, ev: *const u8) {
        if self.is_armed() {
            turn_input(&mut self.det, &mut self.held, view as usize, word(ev, 0xc));
        }
    }

    /// The queued click, taken for the UI pass: its callback, and the argument it was registered with. The flow of `param_get` and `param_set` is open from here until the
    /// page gets input again, so the list the action opens can set the value when the user picks. `None`: nothing queued, or the row was unloaded. This runs inside the
    /// owner and only takes the click; the file runs it outside (`Click::run`), so the callback may call `dk_machine_param_get` and `dk_machine_param_set`, which enter the owner.
    pub unsafe fn take_click<C: CoreApi>(&mut self, core: &C, owners: &[u8]) -> Option<Click> {
        let p = self.pending;
        if p.callback == 0 {
            return None;
        }
        self.pending = NO_CLICK;
        let ctx = click_context(core, owners, &p)?;
        self.held.begin(ctx);
        let k = p.code.wrapping_sub(crate::registry::param_first(core)) as usize;
        let (module, arg) = *self.calls.get(k)?;
        Some(Click {
            action: ClickAction {
                module,
                callback: p.callback,
                arg,
            },
            track: p.track,
            view: p.view,
            code: p.code,
        })
    }

    /// `dk_machine_param_get` and `dk_machine_param_set`, owner half: what the call resolves to (`parameter_access::target`); the firmware half (`parameter_access::read`, `write`) runs outside the owner.
    pub unsafe fn param_target<C: CoreApi>(
        &self,
        core: &C,
        owners: &[u8],
        track: u32,
        word: u32,
    ) -> Result<parameter_access::Target, i32> {
        parameter_access::target(
            self.held.ctx(),
            owners,
            crate::registry::param_first(core),
            crate::device::machine_tracks::holds(core, track),
            track,
            word,
        )
    }

    /// The click that waits for the next UI pass (for the tests of the registry: what `apply` armed).
    pub fn pending(&self) -> Pending {
        self.pending
    }
}

pub(crate) unsafe fn word(p: *const u8, off: usize) -> u32 {
    read_volatile(p.add(off) as *const u32)
}

pub fn turn_input(detector: &mut Detector, held: &mut Held, view: usize, encoder: u32) {
    held.input();
    if encoder.wrapping_sub(1) < ENCODERS {
        detector.turn(view);
    }
}

/// The context of a click: the owner is the module of the clicked parameter row.
pub fn context(p: &Pending, owners: &[u8], first: u32) -> Option<Ctx> {
    let k = p.code.wrapping_sub(first) as usize;
    match owners.get(k) {
        Some(&owner) if owner != 0 => Some(Ctx {
            view: p.view,
            track: p.track,
            owner,
        }),
        _ => None,
    }
}

/// The context of the queued click: the owner is read from the core's parameter rows.
pub fn click_context<C: CoreApi>(c: &C, owners: &[u8], p: &Pending) -> Option<Ctx> {
    context(p, owners, crate::registry::param_first(c))
}
