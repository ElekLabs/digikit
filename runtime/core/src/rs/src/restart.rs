//! The software restart (`dkrt_restart`): the order of its steps, over the effects a host test replaces.
//!
//! Order: the card-busy check first (a busy card refuses before anything is written), then the settings write (only a change the card does not hold yet; `settings::flush_if_dirty`), the log
//! event, the working state, the restart note (`restart_note::leave`: the one write of the selection record, with the reason in its flags), then interrupts masked and the busy check
//! again (no other task can start a transfer now), and last the reset. After the note the card settles (`settle_card`): the settings, the working state and the note are card writes right
//! before `RCR`, and a restart right after card writes froze a Syntakt once (cause open). Stock waits a fixed 3 s after an OS upgrade; here the wait is bounded and short, with tasks running (so the
//! card's own transfers finish), and ends at once when the card is idle (no transfer in flight and DAT0, the card's busy line, high). A refusal after the note went out (the second busy check) withdraws it
//! again (the same record's flags, one more write), so a refused restart leaves the record's flags as they were; the first refusal comes before the note. A failed note or settings write never stops the restart; the write is bounded as before. The busy
//! check stays the last thing before the reset.

use crate::platform::PLATFORM;
use dkrt_abi::platform::Platform;
use dkrt_sdk::*;

/// The effects of the steps (the device's are `Device`; a test records them).
pub(crate) trait Steps {
    /// Is a card transfer in flight?
    unsafe fn card_busy(&self) -> bool;
    /// Mark the restart for `reason` in the selection record on the card (one write).
    unsafe fn leave_note(&self, reason: u32);
    /// Take the mark out of the selection record again (a refused restart leaves no mark: a later power cycle would read it as a restart that never came back).
    unsafe fn withdraw_note(&self);
    /// Write the settings record when it holds a change the card does not.
    unsafe fn flush_settings(&self);
    /// Is the card idle: no transfer in flight and its busy line (DAT0) released?
    unsafe fn card_idle(&self) -> bool;
    /// Log the menu's restart event.
    unsafe fn log(&self);
    /// Save the working state (project into the arena, the arena into the boot record).
    unsafe fn save_working_state(&self);
}

/// The longest wait for an idle card before the reset, in milliseconds (one poll each, tasks running).
pub(crate) const SETTLE_MS: u32 = 500;

/// Wait up to `SETTLE_MS` for the card to be idle; return at once when it is. Never fails: a card that stays busy is left to the busy check that follows with the mask on.
unsafe fn settle_card<P: Platform, S: Steps>(p: &P, steps: &S) {
    let mut waited = 0;
    while waited < SETTLE_MS && !steps.card_idle() {
        p.sleep_us(1000);
        waited += 1;
    }
}

/// `dkrt_restart` over `steps` and the platform `p`: `E_CARD_BUSY` when a transfer is in flight, else it does not return.
pub(crate) unsafe fn run<P: Platform, S: Steps>(p: &P, steps: &S, reason: u32) -> i32 {
    if steps.card_busy() {
        return E_CARD_BUSY;
    }
    steps.flush_settings();
    steps.log();
    steps.save_working_state();
    steps.leave_note(reason);
    settle_card(p, steps);
    let sr = p.irq_mask();
    if steps.card_busy() {
        p.irq_restore(sr);
        // the note is on the card: only a restart that goes on may leave it
        steps.withdraw_note();
        return E_CARD_BUSY;
    }
    p.soft_reset()
}

struct Device;

impl Steps for Device {
    unsafe fn card_busy(&self) -> bool {
        crate::api::card_busy()
    }
    unsafe fn card_idle(&self) -> bool {
        crate::api::card_idle()
    }
    unsafe fn leave_note(&self, reason: u32) {
        crate::restart_note::leave(reason);
    }
    unsafe fn withdraw_note(&self) {
        crate::restart_note::withdraw();
    }
    unsafe fn flush_settings(&self) {
        // a settings change younger than the write delay would be lost to the reset: write it now (a failure is in the log; the restart goes on)
        crate::settings::flush_if_dirty();
    }
    unsafe fn log(&self) {
        crate::dlog::ev(
            logk::MENU,
            crate::dlog::INFO,
            [logk::MENU_RESTART, 0, 0, 0, 0],
        );
    }
    unsafe fn save_working_state(&self) {
        crate::api::save_working_state();
    }
}

/// The restart of the device for `reason` (`restart_note::REASON_*`).
pub(crate) unsafe fn restart(reason: u32) -> i32 {
    run(&PLATFORM, &Device, reason)
}

#[cfg(test)]
mod tests;
