//! The knob values of the effects in the project's part, on the side of `Knobs`: an effect arrives in a row, the pass of the project (`PartPass`) says an image was installed or the
//! stock loader ran in place on a kit, and a save takes them. What is done with them is `Kept`; this file gives it the effect's identity and the kits' arrays.
//!
//! Per UI pass the work is bounded: an install writes the placed rows (at most `MAX_FX`) of the 129 kits once, a pass over marked kits does the same for each marked kit (all 129
//! at a project decode, then none), and a freeze folds each row once.
use super::kit_arrays::KitArrays;
use super::Knobs;
use crate::image::*;
use crate::project_part::{
    key_of, short_name, Arrival, Identity, Kept, KitWords, News, Notices, PartPass, ProjectKits,
    ProjectLink, Words, NAME_MAX,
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
        let mut kits = ProjectKits::of(core, link).map(|kits| KitArrays::new(core, inf, kits));
        let reached = self.kept.arrive(
            core,
            link,
            kits.as_mut().map(|kits| kits as &mut dyn KitWords),
            k,
            Arrival {
                id: identity,
                name: short,
            },
            &mut notices,
        );
        self.seeds += 1;
        self.publish_counts();
        (notices, reached)
    }

    /// Work off the news of a pass: an image was installed (every placed effect gets its values in all kits), else the kits the loader ran on get their saved values.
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
        if let Some(read) = self.kept.project(link, news, &mut kits, true) {
            pass.note_read(core, read, notices);
        }
        if news.installed {
            self.unpublish_forgotten(core, inf);
        }
    }

    /// What a save takes of the knobs: the rows' effects and the kits' words that hold their values.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn for_save<'a, C: CoreApi>(
        &mut self,
        core: &'a C,
        kits: ProjectKits,
    ) -> Option<(&mut Kept, KitArrays<'a, C>)> {
        let inf = info(core);
        (!inf.is_null()).then(|| (&mut self.kept, KitArrays::new(core, inf, kits)))
    }

    /// The values of the kit or the project are new: every row jumps to them, it does not glide.
    pub(crate) fn jump(&mut self) {
        self.controls.jump_all();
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
