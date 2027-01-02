//! The values of the effects (the knob values and the send amounts) against the kits and the project's part: the UI-loop pass, and what a save takes.
use super::Fx;
use crate::image;
use crate::project_part::{Notices, ProjectKits, TAG};
use dkrt_abi::core_api::CoreApi;

impl Fx {
    /// The UI-loop pass over the values of the knobs and the send amounts: the DSP rows that are free to take a value are asked once, and both owners work from that set.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn tick_values<C: CoreApi>(&mut self, core: &C) {
        self.project_pass(core);
        let live = self.dsp.live_rows(core);
        self.knobs.tick(core, &self.effects, live, &self.dsp);
        self.sends.tick(core, &self.effects, live);
    }

    /// The pass of the project: the reserve, then what the project service and the stock loader told since the last pass, worked off by the knob values and the send amounts, and
    /// the part brought up to date when a save waits.
    unsafe fn project_pass<C: CoreApi>(&mut self, core: &C) {
        if image::info(core).is_null() {
            return;
        }
        let placed = self.knobs.placed() + self.sends.placed();
        self.part.reserve(self.project, placed);
        let mut notices = Notices::none();
        if let Some(news) = self.part.take(core, self.project, &mut notices) {
            if news.installed {
                // the routes of the settings are the installed project's now
                self.route_change.installed();
                self.route_view.publish(core, &self.effects);
            }
            if news.new_values() {
                self.knobs.jump();
            }
            self.knobs
                .project(core, self.project, &news, &mut self.part, &mut notices);
            self.sends
                .project(core, self.project, &news, &mut self.part, &mut notices);
            if news.freeze {
                self.collect_values(core, news.kits, &mut notices);
            }
        }
        self.show(notices);
    }

    /// The service goes (a reload of fx, or of the project service that takes it down): the values of every row and cell, placed or parked, go into the part first, so the next
    /// start finds them. What could not be kept is shown. Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(super) unsafe fn save_values<C: CoreApi>(&mut self, core: &C) {
        if self.project.bytes(TAG).is_err() {
            return;
        }
        if let Some(kits) = ProjectKits::of(core, self.project) {
            let mut notices = Notices::none();
            self.collect_values(core, kits, &mut notices);
            self.show(notices);
        }
    }

    /// Both kinds of values into the part, the placed effects of both before the ones that left (`Kept::collect`).
    unsafe fn collect_values<C: CoreApi>(
        &mut self,
        core: &C,
        kits: ProjectKits,
        notices: &mut Notices,
    ) {
        let link = self.project;
        let Some((knobs, knob_words)) = self.knobs.for_save(core, kits) else {
            return;
        };
        let mut sends = self.sends.for_save(core, kits);
        let mut read = Ok(());
        for placed in [true, false] {
            read = read.and(knobs.collect(core, link, &knob_words, placed, notices));
            if let Some((sends, amounts)) = sends.as_mut() {
                read = read.and(sends.collect(core, link, amounts, placed, notices));
            }
        }
        self.part.note_read(core, read, notices);
    }
}
