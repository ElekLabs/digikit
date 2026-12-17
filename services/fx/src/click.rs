//! The click of an effect knob (the machine design, docs/design/machine-page-click.md, on the effect pages): a press of an encoder's key and its release with no turn in between,
//! on a knob of a loaded effect whose module gave it a callback (`dk_fx_param_on_click`). The hooks at the entry of the shared parameter page's key and turn handlers
//! (`cf.page.hook.param_key`, `cf.page.hook.param_turn`; the effect pages inherit both) feed the detector; the page itself says which parameter code sits under the encoder
//! (its vtable slot 47, asked outside the owner), and only a code of this service's knob rows can make a click, so the other pages that share the handlers are left as they are.
//! The callback runs from the next UI pass (the file's `tick`), outside the owner: `void fn(void *arg, u32 track)` with `track` 0 (an effect's values belong to the kit).
//! From the callback until the page gets its next key or turn, `dk_fx_param_set` may set the words of that effect (`target`): the list the callback opened sets them on a pick.
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;

use crate::builder::FX_KNOBS;
use crate::fxpage;

mod detector;
#[cfg(test)]
mod tests;

pub use detector::*;

/// Called outside the flow of a click (`DK_PARAM_E_STATE` of <dk/platform/param.h>).
pub const E_STATE: i32 = -0x10001;
/// A word the clicked effect does not have (`DK_PARAM_E_ARG`).
pub const E_ARG: i32 = -0x10002;

/// The callback of a knob (0: none) and the `arg` it is called with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Action {
    pub callback: u32,
    pub arg: u32,
}

const NO_ACTION: Action = Action {
    callback: 0,
    arg: 0,
};

/// A click taken from the queue (`Clicks::take_click`): what the file runs outside the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Click {
    action: Action,
}

impl Click {
    pub fn action(&self) -> Action {
        self.action
    }

    /// Call the module's callback: `void fn(void *arg, u32 track)`, track 0.
    ///
    /// # Safety
    /// The callback is code of a loaded module: taken in the same UI pass, so `detach` has not dropped its image. Run it outside the owner.
    pub unsafe fn run(self) {
        let call: unsafe extern "C" fn(u32, u32) = core::mem::transmute(self.action.callback as usize);
        call(self.action.arg, 0);
    }
}

/// The click state of the effect pages, in the owner `Fx`: the detector, the callback of each knob of each effect row, the click that waits for the next UI pass and the
/// effect row whose words `dk_fx_param_set` may set.
pub struct Clicks {
    det: Detector,
    actions: [[Action; FX_KNOBS]; MAX_FX],
    /// The module (record + 1) whose effect each row's actions belong to (0: none).
    owner: [u8; MAX_FX],
    /// The number of knobs that have an action: 0 keeps both hooks at one test.
    armed: u32,
    /// The knob (effect row, word) of the click that waits.
    pending: Option<(usize, usize)>,
    /// The effect row of the open click flow.
    held: Option<usize>,
}

impl Default for Clicks {
    fn default() -> Clicks {
        Clicks::new()
    }
}

impl Clicks {
    pub const fn new() -> Clicks {
        Clicks {
            det: Detector::new(),
            actions: [[NO_ACTION; FX_KNOBS]; MAX_FX],
            owner: [0; MAX_FX],
            armed: 0,
            pending: None,
            held: None,
        }
    }

    /// Take the click id of encoder 0 (the tests give their own).
    pub fn bind_encoders(&mut self, first: u32) {
        self.det.bind(first);
    }

    /// Resolve the click id of encoder 0 once, at the service start, from this service's device table (`click_ids`; 0: the device has none, so no click).
    pub fn bind_device<C: CoreApi>(&mut self, core: &C) {
        self.bind_encoders(crate::click_ids::first_encoder(core.device_id()));
    }

    /// The actions of the knobs of effect row `k`, which module `owner` (record + 1) loaded: `apply` gives them, from the module's `dk_fx_param_on_click` calls.
    pub fn set_row(&mut self, k: usize, owner: u8, actions: &[Action; FX_KNOBS]) {
        if k >= MAX_FX {
            return;
        }
        self.actions[k] = *actions;
        self.owner[k] = owner;
        self.recount();
    }

    /// Forget the actions of every row of module `owner` (record + 1): the module goes away, so none of its callbacks may run, and its click flow ends.
    pub fn forget_owner(&mut self, owner: u8) {
        let mut k = 0;
        while k < MAX_FX {
            if self.owner[k] == owner {
                self.actions[k] = [NO_ACTION; FX_KNOBS];
                self.owner[k] = 0;
                if matches!(self.pending, Some((p, _)) if p == k) {
                    self.pending = None;
                }
                if self.held == Some(k) {
                    self.held = None;
                }
            }
            k += 1;
        }
        self.recount();
    }

    fn recount(&mut self) {
        let mut n = 0;
        for row in &self.actions {
            for a in row {
                if a.callback != 0 {
                    n += 1;
                }
            }
        }
        // SAFETY: a field of the owner; the volatile write keeps the hooks' reads honest
        unsafe { write_volatile(addr_of_mut!(self.armed), n) };
    }

    /// Whether any knob has an action.
    pub fn is_armed(&self) -> bool {
        // SAFETY: as in `recount`
        unsafe { read_volatile(addr_of!(self.armed)) != 0 }
    }

    /// First half of the key hook: every key event of the page ends the click flow; `Some(encoder)` is a click. The caller asks the page for the encoder's code outside the owner.
    pub fn key(&mut self, view: usize, code: u32, flags: u32) -> Option<u32> {
        if !self.is_armed() {
            return None;
        }
        self.held = None;
        self.det.key(view, code, flags)
    }

    /// Second half: queue the action of parameter `code` (what the page maps the clicked encoder to), if it is a knob of a loaded effect with an action. `first` is the code of
    /// row 0's word 0 (`fxpage::param_first`).
    pub fn queue(&mut self, first: u32, code: i32) {
        if let Some((k, j)) = fxpage::row_word(first, code) {
            if j < FX_KNOBS && self.owner[k] != 0 && self.actions[k][j].callback != 0 {
                self.pending = Some((k, j));
            }
        }
    }

    /// The turn hook: a turn ends the click flow, and a press that waits becomes a coarse step.
    pub fn turn(&mut self, view: usize, encoder: u32) {
        if !self.is_armed() {
            return;
        }
        self.held = None;
        if encoder.wrapping_sub(1) < ENCODERS {
            self.det.turn(view);
        }
    }

    /// The queued click, taken for the UI pass: its action. The flow of `dk_fx_param_set` is open from here until the page gets input again. `None`: nothing queued.
    pub fn take_click(&mut self) -> Option<Click> {
        let (k, j) = self.pending.take()?;
        let action = self.actions[k][j];
        if action.callback == 0 {
            return None;
        }
        self.held = Some(k);
        Some(Click { action })
    }

    /// `dk_fx_param_set`, owner half: the effect row and word to set. `E_STATE` outside a click flow, `E_ARG` for a word past MIX.
    pub fn target(&self, word: u32) -> Result<(usize, usize), i32> {
        let k = self.held.ok_or(E_STATE)?;
        if word as usize >= fxpage::ROW_WORDS {
            return Err(E_ARG);
        }
        Ok((k, word as usize))
    }
}
