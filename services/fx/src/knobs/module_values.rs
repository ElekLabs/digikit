//! The values of the effects in the project's part, on the side of `Knobs`: an effect arrives in a row, the project service says an image was installed or is about to be frozen, and the
//! stock loader ran in place on a kit. The rules are `RowValues` (`row_values.rs`); this file gives them the kits' arrays, the part's window and the notices of what could not be kept.
//!
//! Per UI pass (`project_pass`) the work is bounded: an install writes the placed rows (at most `MAX_FX`) of the 129 kits once, a pass over marked kits does the same for each marked kit
//! (all 129 at a project decode, then none), and a freeze folds each row once.
use super::identity::{key_of, Identity};
use super::kit_arrays::KitArrays;
use super::kit_words::Words;
use super::kits_loaded;
use super::part_bytes::Foreign;
use super::part_entry::Refusal;
use super::project_link::{self, ProjectLink, ProjectWindow, BEFORE_FREEZE, INSTALLED, TAG};
use super::row_values::NotKept;
use super::Knobs;
use crate::effects::Effects;
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::{logk, E_BUSY};

/// The bytes of the image the part keeps free for each placed effect: its entry with every kit turned (`1 + 4 + 1 + 1 + 16 + 128 * (1 + 1 + 16)` less the version byte).
pub(crate) const ENTRY_RESERVE: u32 = 2326;
/// The characters of an effect's name a toast shows.
pub(crate) const NAME_MAX: usize = 12;

/// What the user is to be told: the values of an effect were not kept (its name), or the part of the project is not readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    NotKept([u8; NAME_MAX]),
    Ignored,
}

/// The notices of one verb: at most one for each effect row, and the unreadable part.
pub struct Notices {
    items: [Option<Notice>; MAX_FX + 2],
    n: usize,
}

impl Notices {
    pub(crate) fn none() -> Notices {
        Notices {
            items: [None; MAX_FX + 2],
            n: 0,
        }
    }

    fn push(&mut self, notice: Notice) {
        if self.n < self.items.len() {
            self.items[self.n] = Some(notice);
            self.n += 1;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Notice> + '_ {
        self.items[..self.n].iter().flatten().copied()
    }
}

impl Knobs {
    /// The identity of the effect record `b` of module `owner` in row `k` (its defaults are the row's, as `lease` wrote them).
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
        let tail = module.rsplit(|c| *c == b'/').next().unwrap_or(module);
        let mut short = [0u8; NAME_MAX];
        let m = tail.len().min(NAME_MAX);
        short[..m].copy_from_slice(&tail[..m]);
        (
            Identity {
                key: key_of(module, rd32(b.add(12))),
                nknob: rd32(b.add(8)) as u8,
                defaults,
            },
            short,
        )
    }

    /// The name a notice about the effect `key` shows: the one noted when it arrived (empty when it never did in this session).
    fn name_of(&self, key: u32) -> [u8; NAME_MAX] {
        self.names
            .iter()
            .find(|(k, _)| *k == key && key != 0)
            .map_or([0; NAME_MAX], |(_, n)| *n)
    }

    fn note(
        &mut self,
        mut dropped: impl Iterator<Item = NotKept>,
        core: &impl CoreApi,
        out: &mut Notices,
    ) {
        for lost in dropped.by_ref() {
            self.not_kept(core, lost, out);
        }
    }

    fn not_kept<C: CoreApi>(&self, core: &C, lost: NotKept, out: &mut Notices) {
        let why = match lost.why {
            Refusal::Full => 1,
            Refusal::Foreign => 2,
        };
        // SAFETY: logging
        unsafe {
            core.log(
                logk::FX_VALUES_NOT_KEPT,
                logk::F_ERROR,
                [lost.key, why, 0, 0, 0],
            )
        };
        out.push(Notice::NotKept(self.name_of(lost.key)));
    }

    /// The effect record `b` of module `owner` is placed in row `k`: its knob count, and the effect ID and the defaults handed to the kit hooks (the defaults first, then the ID, so a
    /// kit load between the two stores cannot restore values against defaults that are not there yet). Its values come into all kits: the effect that was in the row keeps its own (the same
    /// effect again: they stay), another one has its values folded into the project's part first. Safe to repeat. The notices say which effect lost its values.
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
    ) -> Notices {
        let inf = info(core);
        self.nknob[k] = rd32(b.add(8)) as u8;
        let id = rd32(b.add(12));
        self.publish_row(core, inf, k, id);
        let (identity, short) = self.identity(core, owner, k, b);
        let mut notices = Notices::none();
        if let Some(mut kits) = KitArrays::of(core, inf, link) {
            let mut win = ProjectWindow(link);
            let present = link.bytes(TAG).is_ok();
            let dropped = self.values.arrive(&mut win, &mut kits, k, identity);
            // nothing can be kept when no project is current: the values are the defaults of the next project
            if present {
                self.note(dropped.into_iter().flatten(), core, &mut notices);
            }
        } else {
            self.values.place_only(k, identity);
            self.install_due = true;
        }
        self.names[k] = (identity.key, short);
        self.seeds += 1;
        self.publish_counts();
        notices
    }

    /// The pass of the project: register the part when the reserve changed, then work off what the project service and the stock loader told since the last pass, in this order: an image
    /// was installed (every placed effect gets its values in all kits, and the set of loaded kits is dropped: the install covers them), else the kits the loader ran on get their saved
    /// values, then the part is brought up to date when a save happened. The notices say what could not be kept.
    ///
    /// # Safety
    /// The UI task runs it.
    pub unsafe fn project_pass<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        effects: &Effects,
    ) -> Notices {
        let mut notices = Notices::none();
        let inf = info(core);
        if inf.is_null() {
            return notices;
        }
        self.register(core, link);
        let events = project_link::take_events();
        let installed = events & (1 << INSTALLED) != 0 || self.install_due;
        let freeze = events & (1 << BEFORE_FREEZE) != 0;
        let loaded = kits_loaded::take(core);
        let Some(mut kits) = KitArrays::of(core, inf, link) else {
            return notices;
        };
        let mut win = ProjectWindow(link);
        let placed = self.placed(core, effects);
        if installed {
            self.install_due = false;
            if self.values.installed(&win, &mut kits, &placed).is_err() {
                core.log(logk::FX_PART_IGNORED, logk::F_ERROR, [0; 5]);
                notices.push(Notice::Ignored);
            }
        } else {
            for kit in loaded.kits() {
                self.values.reloaded(&win, &mut kits, kit);
            }
        }
        if freeze {
            match self.values.collect(&mut win, &kits) {
                Ok(unsaved) => self.note(unsaved.into_iter().flatten(), core, &mut notices),
                Err(Foreign) => {
                    core.log(logk::FX_PART_IGNORED, logk::F_ERROR, [0; 5]);
                    notices.push(Notice::Ignored);
                }
            }
        }
        notices
    }

    /// The identities of the placed effects, by row: what an install gives values to.
    unsafe fn placed<C: CoreApi>(&self, core: &C, effects: &Effects) -> [Option<Identity>; MAX_FX] {
        let mut placed = [None; MAX_FX];
        for (k, p) in placed.iter_mut().enumerate() {
            if effects.is_loaded(k) && self.id[k] != 0 {
                let mut defaults: Words = [0; WORDS];
                for (j, d) in defaults.iter_mut().enumerate() {
                    *d = self.def[k][j] as u16;
                }
                *p = Some(Identity {
                    key: self.names[k].0,
                    nknob: self.nknob[k],
                    defaults,
                });
            }
        }
        let _ = core;
        placed
    }

    /// Tell the project service the reserve the placed effects need (one full entry each): at the first pass and whenever the number changes. A refusal other than busy is logged once
    /// for each new reserve and asked again at the next pass.
    unsafe fn register<C: CoreApi>(&mut self, core: &C, link: &dyn ProjectLink) {
        let want =
            self.values.placed() as u32 * ENTRY_RESERVE + u32::from(self.values.placed() > 0);
        if self.registered && self.told_reserve == want {
            return;
        }
        match link.register(TAG, want) {
            0 => {
                self.registered = true;
                self.told_reserve = want;
                self.refusal_logged = false;
            }
            E_BUSY => {}
            status => {
                if !self.refusal_logged {
                    self.refusal_logged = true;
                    core.log(
                        logk::FX_PART_REFUSED,
                        logk::F_ERROR,
                        [status as u32, 0, 0, 0, 0],
                    );
                }
            }
        }
    }

    /// The effect of row `k` has left the row: its values stay in the row's kit words (a clear or a copy of a kit follows the row) until another effect arrives.
    pub(crate) fn leave_row(&mut self, k: usize) {
        self.values.leave(k);
    }

    /// The reserve the placed effects ask for, as the last registration said (0: none, or not registered yet).
    pub fn told_reserve(&self) -> u32 {
        self.told_reserve
    }

    /// Row `k`'s effect id `iw` helper for tests of the table words.
    #[allow(dead_code)]
    fn table_word(&self, inf: *const u32, word: usize) -> u32 {
        // SAFETY: `inf` is the bound table
        unsafe { iw(inf, word) }
    }
}
