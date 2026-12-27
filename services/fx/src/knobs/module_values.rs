//! The knob values of the effects in the project's part, on the side of `Knobs`: an effect arrives in a row, and the pass of the project (`PartPass`) says an image was installed, a
//! save waits, or the stock loader ran in place on a kit. The rules are `RowValues`; this file gives them the kits' arrays and the part's window.
//!
//! Per UI pass the work is bounded: an install writes the placed rows (at most `MAX_FX`) of the 129 kits once, a pass over marked kits does the same for each marked kit (all 129
//! at a project decode, then none), and a freeze folds each row once.
use super::kit_arrays::KitArrays;
use super::Knobs;
use crate::image::*;
use crate::project_part::{
    key_of, short_name, Arrival, Identity, News, Notices, PartPass, ProjectKits, ProjectLink,
    ProjectWindow, Words, NAME_MAX, TAG,
};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::rd32;

impl Knobs {
    /// The identity of the effect record `b` of module `owner` in row `k` (its defaults are the row's, as `lease` wrote them), and the name a notice shows.
    unsafe fn identity<C: CoreApi>(
        &self,
        core: &C,
        owner: u8,
        k: usize,
        b: *const u8,
    ) -> (Identity, [u8; NAME_MAX]) {
        let name = core.module_name(owner);
        let mut id = [0u8; 32];
        let mut n = 0;
        while n < id.len() && *name.add(n) != 0 {
            id[n] = *name.add(n);
            n += 1;
        }
        let module = &id[..n];
        let mut defaults: Words = [0; WORDS];
        for (j, d) in defaults.iter_mut().enumerate() {
            *d = self.def[k][j] as u16;
        }
        (
            Identity {
                key: key_of(module, rd32(b.add(12))),
                nknob: rd32(b.add(8)) as u8,
                defaults,
            },
            short_name(module),
        )
    }

    /// The effect record `b` of module `owner` is placed in row `k`: its knob count, and the effect ID and the defaults handed to the kit hooks (the defaults first, then the ID, so a
    /// kit load between the two stores cannot restore values against defaults that are not there yet). Its values come into all kits: the effect that was in the row keeps its own (the same
    /// effect again: they stay), another one has its values folded into the project's part first. Safe to repeat. The notices say which effect lost its values. False when the
    /// kits cannot be reached yet: an install is then owed (`PartPass::owe_install`).
    ///
    /// # Safety
    /// `b` is a validated EFFECT record and `lease` has written its rows; the UI task runs it.
    pub unsafe fn seed<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        owner: u8,
        k: usize,
        b: *const u8,
    ) -> (Notices, bool) {
        let inf = info(core);
        self.nknob[k] = rd32(b.add(8)) as u8;
        let id = rd32(b.add(12));
        self.publish_row(core, inf, k, id);
        let (identity, short) = self.identity(core, owner, k, b);
        let mut notices = Notices::none();
        let reached = match ProjectKits::of(core, link) {
            Some(kits) => {
                let mut kits = KitArrays::new(core, inf, kits);
                let present = link.bytes(TAG).is_ok();
                let mut win = ProjectWindow(link);
                let arrival = Arrival {
                    id: identity,
                    name: short,
                    present,
                };
                self.kept
                    .arrive(core, &mut win, &mut kits, k, arrival, &mut notices);
                true
            }
            None => {
                self.kept.place_only(k, identity, short);
                false
            }
        };
        self.seeds += 1;
        self.publish_counts();
        (notices, reached)
    }

    /// Work off the news of a pass: an image was installed (every placed effect gets its values in all kits), else the kits the loader ran on get their saved values; then the
    /// part is brought up to date when a save waits.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn project<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        news: &News,
        pass: &mut PartPass,
        notices: &mut Notices,
    ) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        let mut kits = KitArrays::new(core, inf, news.kits);
        let mut win = ProjectWindow(link);
        if news.installed {
            match self.kept.installed(&win, &mut kits, true) {
                Ok(()) => pass.readable(),
                Err(_) => pass.ignored(core, notices),
            }
            self.unpublish_forgotten(core, inf);
        } else if news.loaded.any() {
            self.kept.reloaded(&win, &mut kits, &|k| news.loaded.has(k));
        }
        if news.freeze {
            match self.kept.collect(core, &mut win, &kits, notices) {
                Ok(()) => pass.readable(),
                Err(_) => pass.ignored(core, notices),
            }
        }
    }

    /// The service goes (a reload of fx, or of the project service that takes it down): the values of every row, placed or parked, go into the part first, so the next start finds them.
    /// Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn save<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        notices: &mut Notices,
    ) {
        let inf = info(core);
        if inf.is_null() || link.bytes(TAG).is_err() {
            return;
        }
        if let Some(kits) = ProjectKits::of(core, link) {
            let kits = KitArrays::new(core, inf, kits);
            // a part that cannot be read is left as it is; the service is going and tells nothing
            let _ = self
                .kept
                .collect(core, &mut ProjectWindow(link), &kits, notices);
        }
    }

    /// The effects whose knob values the part keeps free room for.
    pub(crate) fn placed(&self) -> usize {
        self.kept.placed()
    }

    /// The effect of row `k` has left the row: its values stay in the row's kit words (a clear or a copy of a kit follows the row) until another effect arrives.
    pub(crate) fn leave_row(&mut self, k: usize) {
        self.kept.leave(k);
    }
}
