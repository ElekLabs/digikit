//! The amounts and the project's part: an effect arrives in a cell, and the pass of the project (`PartPass`) says an image was installed, a save waits, or the stock loader ran on a
//! kit.
use super::kit_amounts::{clamped, pack, KitAmounts};
use super::live::{counts_of_assigns, words_of};
use super::Sends;
use crate::effects::Effect;
use crate::image::send_layout::*;
use crate::image::{kit, send_info, WORDS};
use crate::project_part::{
    send_key_of, short_name, Arrival, Identity, News, Notices, PartPass, ProjectKits, ProjectLink,
    ProjectWindow, TAG,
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
        if self.used() == 1 {
            // no cell watched the loaders until now: what they counted is not news
            self.nsound = core.rd(iw(inf, w::NSOUND));
            self.nassign = counts_of_assigns();
            self.settle = 0;
        }
        self.start[c] = Sends::device_amounts(core, effect);
        let module = effect.id().as_bytes();
        let identity = Identity {
            key: send_key_of(module, id),
            nknob: WORDS as u8,
            defaults: pack(&self.start[c]),
        };
        let amounts = KitAmounts::new(core, inf);
        let reached = match ProjectKits::of(core, link) {
            Some(kits) => {
                let present = link.bytes(TAG).is_ok();
                let arrival = Arrival {
                    id: identity,
                    name: short_name(module),
                    present,
                };
                self.kept.arrive(
                    core,
                    &mut ProjectWindow(link),
                    &mut amounts.of_project(kits),
                    c,
                    arrival,
                    &mut notices,
                );
                true
            }
            None => {
                self.kept.place_only(c, identity, short_name(module));
                false
            }
        };
        // every cell reads the live kit again at the next pass; this one now, for the DSP words that go with the row
        self.kit = 0;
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
    /// the loader ran on get their saved amounts; then the part is brought up to date when a save waits.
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
        let mut kits = KitAmounts::new(core, inf).of_project(news.kits);
        let mut win = ProjectWindow(link);
        let mut wrote_live = false;
        if news.installed {
            match self.kept.installed(&win, &mut kits, !news.built) {
                Ok(()) => pass.readable(),
                Err(_) => pass.ignored(core, notices),
            }
            wrote_live = !news.built;
        } else if news.loaded.any() {
            self.kept.reloaded(&win, &mut kits, &|k| news.loaded.has(k));
            wrote_live = news
                .kits
                .number_of(live)
                .is_some_and(|k| news.loaded.has(k));
        }
        if wrote_live && live != 0 {
            self.read(&KitAmounts::new(core, inf), live);
        }
        if news.freeze {
            match self.kept.collect(core, &mut win, &kits, notices) {
                Ok(()) => pass.readable(),
                Err(_) => pass.ignored(core, notices),
            }
        }
    }

    /// The service goes: the amounts of every cell, placed or parked, go into the part first, so the next start finds them. Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn save<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        notices: &mut Notices,
    ) {
        let inf = send_info(core);
        if inf.is_null() || link.bytes(TAG).is_err() {
            return;
        }
        if let Some(kits) = ProjectKits::of(core, link) {
            let kits = KitAmounts::new(core, inf).of_project(kits);
            // a part that cannot be read is left as it is; the service is going and tells nothing
            let _ = self
                .kept
                .collect(core, &mut ProjectWindow(link), &kits, notices);
        }
    }
}
