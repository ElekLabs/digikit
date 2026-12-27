//! `Kept`: the values of one kind that fx keeps in the project, by effect: which effect's values each row holds (`RowValues`), the names a notice shows and what was told already.
//! The knob values are one (a row is an effect row), the send amounts another (a row is a send cell).
use super::identity::Identity;
use super::kit_words::KitWords;
use super::notices::{Notice, Notices, NAME_MAX};
use super::part_bytes::{Foreign, PartBytes};
use super::part_entry::Refusal;
use super::part_window::PartWindow;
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

/// An effect that arrives in a row: its identity, the name a notice shows and whether a project is current.
pub(crate) struct Arrival {
    pub(crate) id: Identity,
    pub(crate) name: [u8; NAME_MAX],
    pub(crate) present: bool,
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

    /// An effect is placed in row `row`: its values come into all kits (`RowValues::arrive`).
    pub(crate) fn arrive<C: CoreApi, W: PartWindow, K: KitWords>(
        &mut self,
        core: &C,
        win: &mut W,
        kits: &mut K,
        row: usize,
        effect: Arrival,
        out: &mut Notices,
    ) {
        self.told &= !(1 << row);
        let dropped = self.values.arrive(win, kits, row, effect.id);
        // with no current project nothing can be kept, and nothing is told
        if effect.present {
            for lost in dropped.into_iter().flatten() {
                self.not_kept(core, lost, out);
            }
        }
        self.names[row] = (effect.id.key, effect.name);
    }

    /// As `arrive`, while the kits cannot be reached: only the row's identity is noted.
    pub(crate) fn place_only(&mut self, row: usize, id: Identity, name: [u8; NAME_MAX]) {
        self.told &= !(1 << row);
        self.values.place_only(row, id);
        self.names[row] = (id.key, name);
    }

    /// The effect of row `row` leaves; its values stay in the kits.
    pub(crate) fn leave(&mut self, row: usize) {
        self.values.leave(row);
    }

    /// A project image was installed. With `write` every placed effect gets its values in all kits; without it the kits stay as the firmware built them. Either way a row without
    /// a placed effect forgets its values.
    pub(crate) fn installed<W: PartWindow, K: KitWords>(
        &mut self,
        win: &W,
        kits: &mut K,
        write: bool,
    ) -> Result<(), Foreign> {
        if write {
            return self.values.installed(win, kits);
        }
        self.values.forget_parked();
        PartBytes::parse(win.bytes()).map(|_| ())
    }

    /// The stock loader ran in place on the kits that `ran` selects (`RowValues::reloaded`).
    pub(crate) fn reloaded<W: PartWindow, K: KitWords>(
        &self,
        win: &W,
        kits: &mut K,
        ran: &dyn Fn(usize) -> bool,
    ) {
        self.values.reloaded(win, kits, ran);
    }

    /// Before a save, and when the service goes: the values of every row into the part. What was not kept is told once.
    pub(crate) fn collect<C: CoreApi, W: PartWindow, K: KitWords>(
        &mut self,
        core: &C,
        win: &mut W,
        kits: &K,
        out: &mut Notices,
    ) -> Result<(), Foreign> {
        let unsaved = self.values.collect(win, kits)?;
        for (row, lost) in unsaved.into_iter().enumerate() {
            match lost {
                Some(lost) => self.not_kept(core, lost, out),
                None => self.told &= !(1 << row),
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
