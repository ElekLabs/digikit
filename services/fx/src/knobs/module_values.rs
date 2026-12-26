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
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::rd32;
use dkrt_sdk::logk;

/// The bytes of the image the part keeps free for each placed effect: its entry with every kit turned (`1 + 4 + 1 + 1 + 16 + 128 * (1 + 1 + 16)` less the version byte).
pub(crate) const ENTRY_RESERVE: u32 = 2326;
/// The characters of an effect's name a toast shows.
pub(crate) const NAME_MAX: usize = 12;

/// The `reason` of the one log kind of the part (`FX_PART`, `sdk/proto/dk/log/machine.proto`).
mod reason {
    /// The values of the effect with the key in the second word were not kept: the part has no room.
    pub(super) const FULL: u32 = 1;
    /// The same: the part is not one this code reads (it is kept as it is).
    pub(super) const FOREIGN: u32 = 2;
    /// The part cannot be read at an install or a save: the kits got the defaults.
    pub(super) const UNREADABLE: u32 = 3;
    /// The project service refused the registration (its status in the second word).
    pub(super) const REFUSED: u32 = 4;
    /// A save found kits that the stock loader ran on since (another project's): their values are not taken, the part keeps what it has.
    pub(super) const LOADED_SINCE: u32 = 5;
}
/// The bit of `told` for a part that cannot be read (the bits below are the effect rows).
const IGNORED_TOLD: u8 = 1 << 7;

/// What the user is to be told: the values of an effect were not kept (its name), or the part of the project is not readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    None,
    NotKept([u8; NAME_MAX]),
    Ignored,
    /// The values changed since the save before are not in this save.
    NotSaved,
}

/// The notices of one verb: at most one for each effect row, and the unreadable part.
pub struct Notices {
    items: [Notice; MAX_FX + 2],
    n: usize,
}

impl Notices {
    pub(crate) fn none() -> Notices {
        Notices {
            items: [Notice::None; MAX_FX + 2],
            n: 0,
        }
    }

    fn push(&mut self, notice: Notice) {
        if self.n < self.items.len() {
            self.items[self.n] = notice;
            self.n += 1;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Notice> + '_ {
        self.items[..self.n].iter().copied()
    }
}

/// Register the part with the project service and log a refusal. A call from the file's `init` before the owner exists (`Fx::start_in` refuses the start on a refusal).
pub(crate) fn register<C: CoreApi>(core: &C, link: &dyn ProjectLink) -> i32 {
    let status = link.register(TAG);
    if status != 0 {
        // SAFETY: logging
        unsafe {
            core.log(
                logk::FX_PART,
                logk::F_ERROR,
                [reason::REFUSED, status as u32, 0, 0, 0],
            )
        };
    }
    status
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

    /// Tell the user, and the log, that the values of the effect in `row` were not kept. Once for each row until its state changes (`told`).
    fn not_kept<C: CoreApi>(&mut self, core: &C, lost: NotKept, out: &mut Notices) {
        if self.told & (1 << lost.row) != 0 {
            return;
        }
        self.told |= 1 << lost.row;
        let why = match lost.why {
            Refusal::Full => reason::FULL,
            Refusal::Foreign => reason::FOREIGN,
        };
        // SAFETY: logging
        unsafe { core.log(logk::FX_PART, logk::F_ERROR, [why, lost.key, 0, 0, 0]) };
        out.push(Notice::NotKept(self.name_of(lost.key)));
    }

    /// The part cannot be read: said once until a save or an install reads it again.
    fn ignored<C: CoreApi>(&mut self, core: &C, out: &mut Notices) {
        if self.told & IGNORED_TOLD == 0 {
            self.told |= IGNORED_TOLD;
            // SAFETY: logging
            unsafe {
                core.log(
                    logk::FX_PART,
                    logk::F_ERROR,
                    [reason::UNREADABLE, 0, 0, 0, 0],
                )
            };
            out.push(Notice::Ignored);
        }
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
        self.told &= !(1 << k);
        if let Some(mut kits) = KitArrays::of(core, inf, link) {
            let mut win = ProjectWindow(link);
            let present = link.bytes(TAG).is_ok();
            let dropped = self.values.arrive(&mut win, &mut kits, k, identity);
            // nothing can be kept when no project is current: the values are the defaults of the next project
            if present {
                for lost in dropped {
                    let Some(lost) = lost else {
                        continue;
                    };
                    self.not_kept(core, lost, &mut notices);
                }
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

    /// The pass of the project: the reserve, then, when the kits can be reached, work off what the project service and the stock loader told since the last pass, in
    /// this order: an image was installed (every placed effect gets its values in all kits, and the set of loaded kits is dropped: the install covers them), else the kits the loader ran on
    /// get their saved values, then the part is brought up to date when a save happened. What cannot be worked off yet (no project in the firmware) stays noted. The notices say what could
    /// not be kept.
    ///
    /// # Safety
    /// The UI task runs it.
    pub unsafe fn project_pass<C: CoreApi>(&mut self, core: &C, link: &dyn ProjectLink) -> Notices {
        let mut notices = Notices::none();
        let inf = info(core);
        if inf.is_null() {
            return notices;
        }
        self.reserve(link);
        let Some(mut kits) = KitArrays::of(core, inf, link) else {
            return notices;
        };
        let events = project_link::take_events();
        let loaded = kits_loaded::take(core);
        let installed = events & (1 << INSTALLED) != 0 || self.install_due;
        let loaded_since = !installed && (loaded.any() || self.loaded_before);
        self.loaded_before = !installed && loaded.any();
        let mut win = ProjectWindow(link);
        if installed {
            self.install_due = false;
            match self.values.installed(&win, &mut kits) {
                Ok(()) => self.told &= !IGNORED_TOLD,
                Err(Foreign) => self.ignored(core, &mut notices),
            }
            self.unpublish_forgotten(core, inf);
        } else if loaded.any() {
            self.values.reloaded(&win, &mut kits, &|k| loaded.has(k));
        }
        if events & (1 << BEFORE_FREEZE) != 0 {
            if loaded_since {
                // stock loaded kits between the save and this pass: they are not the saved project's
                // SAFETY: logging
                unsafe {
                    core.log(
                        logk::FX_PART,
                        logk::F_ERROR,
                        [reason::LOADED_SINCE, 0, 0, 0, 0],
                    )
                };
                notices.push(Notice::NotSaved);
            } else {
                self.collect(core, &mut win, &kits, &mut notices);
            }
        }
        notices
    }

    /// Before a save, and when the service goes: the values of every row into the part.
    fn collect<C: CoreApi>(
        &mut self,
        core: &C,
        win: &mut ProjectWindow<'_>,
        kits: &KitArrays<C>,
        out: &mut Notices,
    ) {
        match self.values.collect(win, kits) {
            Ok(unsaved) => {
                self.told &= !IGNORED_TOLD;
                for (row, lost) in unsaved.into_iter().enumerate() {
                    match lost {
                        Some(lost) => self.not_kept(core, lost, out),
                        None => self.told &= !(1 << row),
                    }
                }
            }
            Err(Foreign) => self.ignored(core, out),
        }
    }

    /// The service goes (a reload of fx, or of the project service that takes it down): the values of every row, placed or parked, go into the part first, so the next start finds them.
    /// Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it.
    pub unsafe fn save<C: CoreApi>(&mut self, core: &C, link: &dyn ProjectLink) {
        let inf = info(core);
        if inf.is_null() || link.bytes(TAG).is_err() {
            return;
        }
        if let Some(kits) = KitArrays::of(core, inf, link) {
            let mut notices = Notices::none();
            self.collect(core, &mut ProjectWindow(link), &kits, &mut notices);
        }
    }

    /// Register the part with the project service: once, in the file's `init` (the service takes it from nowhere else). Registering makes an install due, so the reserve changes in the
    /// pass never do. A refusal is logged and returned: the start is refused.
    pub(crate) fn register_part<C: CoreApi>(&mut self, core: &C, link: &dyn ProjectLink) -> i32 {
        let status = register(core, link);
        self.registered = status == 0;
        self.told_reserve = 0;
        status
    }

    /// The part was registered before the owner existed (`register`).
    pub(crate) fn note_registered(&mut self) {
        self.registered = true;
    }

    /// Tell the project service the reserve the placed effects need (one full entry each) whenever the number changes. It makes nothing due.
    fn reserve(&mut self, link: &dyn ProjectLink) {
        let want =
            self.values.placed() as u32 * ENTRY_RESERVE + u32::from(self.values.placed() > 0);
        if self.registered && want != self.told_reserve && link.reserve(TAG, want) == 0 {
            self.told_reserve = want;
        }
    }

    /// The effect of row `k` has left the row: its values stay in the row's kit words (a clear or a copy of a kit follows the row) until another effect arrives.
    pub(crate) fn leave_row(&mut self, k: usize) {
        self.values.leave(k);
    }

    /// The reserve the placed effects ask for, as the last call said (0: none, or not told yet).
    pub fn told_reserve(&self) -> u32 {
        self.told_reserve
    }
}
