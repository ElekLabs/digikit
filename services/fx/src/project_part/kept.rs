//! `Kept`: the values of one kind that fx keeps in the project, by effect: which effect's values each row holds (`RowValues`), the names a notice shows and what was told already.
//! The knob values are one (a row is an effect row), the send amounts another (a row is a send cell).
use super::identity::Identity;
use super::kit_words::KitWords;
use super::notices::{Notice, Notices, NAME_MAX};
use super::part_bytes::{Foreign, PartBytes};
use super::part_entry::Refusal;
use super::part_pass::News;
use super::part_window::PartWindow;
use super::project_link::{ProjectLink, ProjectWindow, TAG};
use super::row_values::{NotKept, RowValues};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_sdk::logk;

/// The `reason` of the one log kind of the part (`FX_PART`, `sdk/proto/dk/log/machine.proto`).
pub(super) mod reason {
    /// The values of the effect with the key in the second word were not kept: the part has no room.
    pub(crate) const FULL: u32 = 1;
    /// The same: the part is not one this code reads (it is kept as it is).
    pub(crate) const FOREIGN: u32 = 2;
    /// The part cannot be read at an install or a save: the kits got the defaults.
    pub(crate) const UNREADABLE: u32 = 3;
    /// The project service refused the registration (its status in the second word).
    pub(crate) const REFUSED: u32 = 4;
    /// A save found kits that the stock loader ran on since (another project's): their values are not taken, the part keeps what it has.
    pub(crate) const LOADED_SINCE: u32 = 5;
}

/// An effect that arrives in a row: its identity and the name a notice shows.
pub(crate) struct Arrival {
    pub(crate) id: Identity,
    pub(crate) name: [u8; NAME_MAX],
}

pub(crate) struct Kept {
    values: RowValues,
    /// The key and the short name of the effect each row last got.
    names: [(u32, [u8; NAME_MAX]); MAX_FX],
    /// Bit `k`: the user was told that the values of the effect in row `k` were not kept, and is not told again until that changes.
    told: u8,
}

impl Kept {
    pub(crate) const fn new(values: RowValues) -> Self {
        Kept {
            values,
            names: [(0, [0; NAME_MAX]); MAX_FX],
            told: 0,
        }
    }

    /// The effects placed.
    pub(crate) fn placed(&self) -> usize {
        self.values.placed()
    }

    /// The key of the effect whose values row `row` holds (placed or parked).
    pub(crate) fn key(&self, row: usize) -> Option<u32> {
        self.values.key(row)
    }

    /// Some row holds values, of a placed effect or of one that left.
    pub(crate) fn holds_any(&self) -> bool {
        (0..MAX_FX).any(|row| self.key(row).is_some())
    }

    /// An effect is placed in row `row`. With the `kits` in reach its values come into all kits (`RowValues::arrive`), and what was not kept of the effects it replaces is told;
    /// without them only the row's identity is noted. False then: an install is owed (`PartPass::owe_install`).
    pub(crate) fn arrive<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        kits: Option<&mut dyn KitWords>,
        row: usize,
        effect: Arrival,
        out: &mut Notices,
    ) -> bool {
        let Arrival { id, name } = effect;
        self.told &= !(1 << row);
        let reached = kits.is_some();
        match kits {
            Some(kits) => {
                // with no current project nothing can be kept, and nothing is told
                let present = link.bytes(TAG).is_ok();
                let dropped = self.values.arrive(&mut ProjectWindow(link), kits, row, id);
                if present {
                    for lost in dropped.into_iter().flatten() {
                        self.not_kept(core, lost, out);
                    }
                }
            }
            None => self.values.place_only(row, id),
        }
        self.names[row] = (id.key, name);
        reached
    }

    /// The effect of row `row` leaves; its values stay in the kits.
    pub(crate) fn leave(&mut self, row: usize) {
        self.values.leave(row);
    }

    /// Work off what a pass brought: an installed image, else the kits the stock loader ran on in place. An install gives the placed effects their values in all kits when `write`,
    /// and leaves the kits as the firmware built them otherwise; either way a row without a placed effect forgets its values. At an install, whether the part could be read
    /// (`PartPass::note_read`).
    pub(crate) fn project(
        &mut self,
        link: &dyn ProjectLink,
        news: &News,
        kits: &mut dyn KitWords,
        write: bool,
    ) -> Option<Result<(), Foreign>> {
        let win = ProjectWindow(link);
        if news.installed {
            return Some(if write {
                self.values.installed(&win, kits)
            } else {
                self.values.forget_parked();
                PartBytes::parse(win.bytes()).map(|_| ())
            });
        }
        if news.loaded.any() {
            self.values.reloaded(&win, kits, &|k| news.loaded.has(k));
        }
        None
    }

    /// Before a save, and when the service goes: the values of every row of every kind into the part, those of the placed effects of all kinds before those that left, so that a
    /// parked entry never takes the room reserved for a placed one. What was not kept is told once. `Foreign`: the part cannot be read and stays as it is.
    pub(crate) fn collect<C: CoreApi>(
        core: &C,
        link: &dyn ProjectLink,
        kinds: &mut [Option<(&mut Kept, &dyn KitWords)>],
        out: &mut Notices,
    ) -> Result<(), Foreign> {
        let mut win = ProjectWindow(link);
        for placed in [true, false] {
            for (kept, kits) in kinds.iter_mut().flatten() {
                let unsaved = kept.values.collect_rows(&mut win, *kits, placed)?;
                for (row, lost) in unsaved.into_iter().enumerate() {
                    match lost {
                        Some(lost) => kept.not_kept(core, lost, out),
                        None if kept.values.is(row, placed) => kept.told &= !(1 << row),
                        None => {}
                    }
                }
            }
        }
        Ok(())
    }

    /// Tell the user, and the log, that the values of the effect in `row` were not kept.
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
        // the name noted when the effect arrived (empty when it never did in this session)
        let name = self
            .names
            .iter()
            .find(|(k, _)| *k == lost.key && lost.key != 0)
            .map_or([0; NAME_MAX], |(_, n)| *n);
        out.push(Notice::NotKept(name));
    }
}
