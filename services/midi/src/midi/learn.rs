//! The wiring of LEARN: the keys, the knob, the control word, the save and the light, around [`Learn`](crate::learn::Learn) and [`HeldKeys`](crate::held_keys::HeldKeys).
use super::calls::on_ui_task;
use super::{Host, Midi};
use crate::held_keys::Press;
use crate::learn::{LearnState, Stage, BLINK_TICKS};
use crate::mappings::{Mapping, ACTION, MODULE};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;

impl<H: Host> Midi<H> {
    /// Turn LEARN on; while it is on this changes nothing.
    pub fn learn_start<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        self.open(core)?;
        // a caller that asks again has a full second to show it
        self.learn.heard();
        if self.learn.start(self.host.now()) {
            // a NO that is down began before LEARN
            self.keys.drop_tap();
        }
        Ok(())
    }

    /// Turn LEARN on, if it is off, with the action or setting `target` selected: the next control (or note, for an action) is for it. The save judges it, as any mapping.
    pub fn learn_action<C: CoreApi>(&mut self, core: &C, target: TargetId) -> Result<(), Status> {
        self.learn_start(core)?;
        let mut label = [0; ACTION_LABEL_BYTES];
        let setting = self.host.setting(target, &mut label);
        self.host.word().arm(!setting);
        let action = Mapping {
            target: if setting { MODULE } else { ACTION } << 5,
            to: 127,
            param: target,
            ..Mapping::NONE
        };
        self.learn.select(Ok(action), self.host.now());
        Ok(())
    }

    /// Turn LEARN off; while it is off this changes nothing.
    pub fn learn_stop<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        on_ui_task(core)?;
        self.learn.stop();
        self.host.word().disarm();
        Ok(())
    }

    /// Put the state into `out`. `shown`: the asker shows LEARN, and its asking is what keeps LEARN on ([`UNHEARD`](crate::learn::UNHEARD)); another reader changes
    /// nothing.
    #[inline(never)]
    pub fn learn_read<C: CoreApi>(
        &mut self,
        core: &C,
        shown: bool,
        out: &mut LearnState,
    ) -> Result<(), Status> {
        on_ui_task(core)?;
        if shown {
            self.learn.heard();
        }
        *out = *self.learn.state();
        if out.stage != Stage::Off {
            if let Some(page) = self.host.open_page(core) {
                out.page = self.host.page_number(page) + 1;
            }
        }
        Ok(())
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
                    self.host.word().arm(false);
                } else {
                    self.host.word().disarm();
                }
                self.learn.select(knob, self.host.now());
                true
            }
        }
    }

    /// Once per UI pass: the control that the MIDI task caught, the time-out and the light.
    pub(super) fn learn_tick<C: CoreApi>(&mut self, core: &C) {
        if self.learn.stage() == Stage::Off {
            return;
        }
        let now = self.host.now();
        if let Some((source, number)) = self.host.word().take() {
            if self.learn.take(source, number, now) {
                let mapping = self.learn.state().mapping;
                let slot = self.add(core, &mapping);
                self.learn.saved(slot);
            }
        }
        if self.learn.tick(now) {
            self.host.light(core, BLINK_TICKS);
        } else if self.learn.stage() == Stage::Off {
            self.host.word().disarm();
        }
    }
}

#[cfg(test)]
mod tests;
