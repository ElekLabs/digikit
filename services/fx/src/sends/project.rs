//! The amounts and the project's part: an effect arrives in a cell, the pass of the project (`PartPass`) says an image was installed or the stock loader ran on a kit, and a save
//! takes them. What is done with them is `Kept`; this file gives it the effect's identity and the kits' amounts.
use super::kit_amounts::{clamped, pack, KitAmounts, ProjectAmounts};
use super::live::{counts_of_assigns, words_of};
use super::Sends;
use crate::effects::Effect;
use crate::image::send_layout::*;
use crate::image::{kit, send_info, WORDS};
use crate::project_part::{
    send_key_of, short_name, Arrival, Identity, Kept, KitWords, News, Notices, PartPass,
    ProjectKits, ProjectLink,
};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;

impl Sends {
    /// The amounts of a kit that has none of its own, for `effect`: the device's (`fx/send/<module id>`, one byte for each track), else zero.
    fn device_amounts<C: CoreApi>(core: &C, effect: &Effect) -> [u8; AMOUNTS] {
        let mut key = [0u8; KEY_MAX];
        let kn = effect.id().key(b"send/", &mut key);
        let mut a = [0u8; AMOUNTS];
        // SAFETY: a plain read of the settings in the UI task
        let got = unsafe { core.settings_get_from(Scope::Device, &Owner::FX, &key[..kn], &mut a) };
        if !got.holds(AMOUNTS) {
            a = [0; AMOUNTS];
        }
        clamped(a)
    }

    /// The effect `effect` (effect id `id` of its module) is placed in row `k`, which holds a cell: its amounts come into all kits, the ones the cell held before go into the
    /// part under their own effect (the same effect again: they stay), and the DSP words of the row are the live kit's. False when the kits cannot be reached yet: an install is
    /// then owed (`PartPass::owe_install`).
    ///
    /// # Safety
    /// The UI task runs it; `lease` gave the row its cell.
    pub unsafe fn arrive<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        k: usize,
        effect: &Effect,
        id: u32,
    ) -> (Notices, bool) {
        let mut notices = Notices::none();
        let inf = send_info(core);
        if inf.is_null() || self.cell[k] == 0 {
            return (notices, true);
        }
        let c = usize::from(self.cell[k]) - 1;
        if !self.kept.holds_any() {
            // no cell watched the loaders until now: what they counted is not news
            self.nsound = core.rd(iw(inf, w::NSOUND));
            self.nassign = counts_of_assigns();
            self.settle = 0;
        }
        // the effect that held the cell goes into the part from the kits: what a load still owes them goes in first
        self.settle_now(core, inf);
        self.start[c] = Sends::device_amounts(core, effect);
        let module = effect.id().as_bytes();
        let identity = Identity {
            key: send_key_of(module, id),
            nknob: WORDS as u8,
            defaults: pack(&self.start[c]),
        };
        let mut kits =
            ProjectKits::of(core, link).map(|kits| KitAmounts::new(core, inf).of_project(kits));
        let reached = self.kept.arrive(
            core,
            link,
            kits.as_mut().map(|kits| kits as &mut dyn KitWords),
            c,
            Arrival {
                id: identity,
                name: short_name(module),
            },
            &mut notices,
        );
        self.zero_wait[c] = [0; AMOUNTS];
        let live = kit(core, inf);
        self.live[c] = if live == 0 {
            [0; AMOUNTS]
        } else {
            KitAmounts::new(core, inf).read(live, c)
        };
        self.dsp[k] = words_of(&self.live[c]);
        self.want[k] = self.dsp[k];
        (notices, reached)
    }

    /// Work off the news of a pass: an installed image gives all kits its amounts, unless the firmware built them (a new or cleared project: they stay as they are); else the kits
    /// the loader ran on get their saved amounts.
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
        let inf = send_info(core);
        if inf.is_null() {
            return;
        }
        let live = kit(core, inf);
        let loaded = |object: u32| {
            news.loaded.any()
                && news
                    .kits
                    .number_of(object)
                    .is_some_and(|k| news.loaded.has(k))
        };
        // nothing is owed to a kit that the image or the loader now gives its amounts
        if news.installed || loaded(self.kit) {
            self.settle = 0;
        }
        let mut kits = KitAmounts::new(core, inf).of_project(news.kits);
        if let Some(read) = self.kept.project(link, news, &mut kits, !news.built) {
            pass.note_read(core, read, notices);
        }
        let wrote_live = if news.installed {
            !news.built
        } else {
            loaded(live)
        };
        if wrote_live && live != 0 {
            let amounts = KitAmounts::new(core, inf);
            self.follow(&amounts, live);
            self.read(&amounts, live);
        }
    }

    /// What a save takes of the sends: the cells' effects, placed or parked, and the amounts of the kits, with what a load still owes the live one written first.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn to_save<'a, C: CoreApi>(
        &mut self,
        core: &'a C,
        kits: ProjectKits,
    ) -> Option<(&mut Kept, ProjectAmounts<'a, C>)> {
        let inf = send_info(core);
        if inf.is_null() {
            return None;
        }
        self.settle_now(core, inf);
        Some((&mut self.kept, KitAmounts::new(core, inf).of_project(kits)))
    }
}
