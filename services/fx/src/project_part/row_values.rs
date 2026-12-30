//! The values of the effects in the rows: which effect's values each row holds, and the rules that move them between the kits and the project's part (docs/design/digikit-project.md
//! section 9).
//!
//! Values belong to an effect's identity, not to the row. The kits' arrays hold the values of the effect in each row, placed or parked (its effect left, and the values stay where
//! they are, so a clear or a copy of a kit follows the row). The part holds the values of every other effect, and the saved state of these.
use super::identity::Identity;
use super::kit_words::{KitWords, ALL_KITS, PROJECT_KITS};
use super::part_bytes::{Entry, Foreign, PartBytes};
use super::part_entry::{fold, fold_common, Refusal};
use super::part_window::PartWindow;
use crate::image::WORDS;
use dkrt_abi::dsp::MAX_FX;

/// A fold was refused, so the values of the effect with this key were not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NotKept {
    pub(crate) row: usize,
    pub(crate) key: u32,
    pub(crate) why: Refusal,
}

/// The effects a save could not keep, in row order (none: everything was written).
pub(crate) type Unsaved = [Option<NotKept>; MAX_FX];

/// The effect whose values a row holds, and whether it is placed.
#[derive(Clone, Copy)]
struct Row {
    id: Identity,
    placed: bool,
}

/// Which effect's values each row holds, and whether that effect is placed. The only state; the kits and the part are given to each verb. An effect holds at most one row: the lowest at
/// an install, the one it arrives in after.
pub(crate) struct RowValues {
    rows: [Option<Row>; MAX_FX],
    /// The defaults of a saved entry are the values most kits have (the send amounts), else the entry keeps the ones it has (the knob values).
    common: bool,
}

/// The values of `id` into the kits `kit` selects: the entry's saved values, the entry's defaults for the others (for the words it knows), else `id`'s defaults. The part is read once by
/// the caller.
fn give(
    part: Option<&PartBytes>,
    kits: &mut dyn KitWords,
    row: usize,
    id: &Identity,
    kit: &dyn Fn(usize) -> bool,
) {
    let entry = part.and_then(|p| p.find(id.key).1);
    let defaults = id.defaults_over(entry.as_ref());
    for k in (0..ALL_KITS).filter(|k| kit(*k)) {
        for (w, v) in defaults.iter().enumerate() {
            kits.set(k, row, w, *v);
        }
    }
    if let Some(e) = entry {
        for (k, mask, values) in e.kits().filter(|(k, _, _)| kit(*k)) {
            for (w, v) in Entry::values(mask, values, &defaults).iter().enumerate() {
                kits.set(k, row, w, *v);
            }
        }
    }
}

impl RowValues {
    /// No row holds values yet.
    pub(crate) const fn new() -> Self {
        RowValues {
            rows: [None; MAX_FX],
            common: false,
        }
    }

    /// As `new`, for values whose entries take the values most kits have as their defaults (`fold_common`).
    pub(crate) const fn common() -> Self {
        RowValues {
            rows: [None; MAX_FX],
            common: true,
        }
    }

    fn fold_row<W: PartWindow>(
        &self,
        win: &mut W,
        r: Row,
        row: usize,
        kits: &dyn KitWords,
    ) -> Result<(), Refusal> {
        if self.common {
            fold_common(win, &r.id, row, kits)
        } else {
            fold(win, &r.id, row, kits, r.placed)
        }
    }

    /// The rows without a placed effect forget their values: they belonged to the earlier project.
    pub(crate) fn forget_parked(&mut self) {
        for r in &mut self.rows {
            *r = (*r).filter(|r| r.placed);
        }
    }

    /// How many effects are placed.
    pub(crate) fn placed(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.is_some_and(|r| r.placed))
            .count()
    }

    /// Row `row` holds the values of an effect that is placed, or one that is not (`placed`).
    pub(crate) fn is(&self, row: usize, placed: bool) -> bool {
        self.rows[row].is_some_and(|r| r.placed == placed)
    }

    /// The key of the effect whose values row `row` holds (placed or parked).
    pub(crate) fn key(&self, row: usize) -> Option<u32> {
        self.rows[row].map(|r| r.id.key)
    }

    /// A project image was installed (load, restart, power-on, clear, new project): every placed effect gets its saved values in all kits and the scratch kit, else its defaults. A row
    /// without a placed effect forgets its values: they belonged to the earlier project, and the new one's kits were just made. Bytes that are not a part this code reads give defaults and
    /// are reported, so the service can tell the user: they are never changed. Safe to repeat.
    pub(crate) fn installed<W: PartWindow>(
        &mut self,
        win: &W,
        kits: &mut dyn KitWords,
    ) -> Result<(), Foreign> {
        let part = PartBytes::parse(win.bytes());
        self.forget_parked();
        for (row, r) in self.rows.iter().enumerate() {
            if let Some(r) = r {
                give(part.as_ref().ok(), kits, row, &r.id, &|_| true);
            }
        }
        part.map(|_| ())
    }

    /// The effect `id` is placed in row `row` while the kits cannot be reached (the firmware has made no project yet): only the row's identity is noted. The kits get their values at the next
    /// install, which the caller owes then (`PartPass::owe_install`). Safe to repeat.
    pub(crate) fn place_only(&mut self, row: usize, id: Identity) {
        self.rows[row] = Some(Row { id, placed: true });
    }

    /// The effect `id` is placed in row `row`. The same effect as the row holds: its values stay, and a knob it did not have before gets its default in every kit. Another one: the values of the row go into the part under their own key first, then
    /// `id` gets its saved values in all kits (else its defaults). A refused fold drops the values with them: the result names the effect, and the caller must tell the user that the
    /// values of that effect are lost. A row that holds `id` too (parked) is folded and cleared the same way, so one effect's values are in one place. Safe to repeat.
    pub(crate) fn arrive<W: PartWindow>(
        &mut self,
        win: &mut W,
        kits: &mut dyn KitWords,
        row: usize,
        id: Identity,
    ) -> [Option<NotKept>; 2] {
        let mut dropped = [None; 2];
        if let Some(old) = self.rows[row].filter(|r| r.id.key == id.key) {
            // an update of the module may add knobs: no kit holds a value for them yet
            for w in (0..WORDS).filter(|w| id.has(*w) && !old.id.has(*w)) {
                for k in 0..ALL_KITS {
                    kits.set(k, row, w, id.defaults[w]);
                }
            }
            self.rows[row] = Some(Row { id, placed: true });
            return dropped;
        }
        let mut slot = 0;
        for other in 0..MAX_FX {
            let leaves = other == row || self.key(other) == Some(id.key);
            if let (true, Some(old)) = (leaves, self.rows[other]) {
                if let Err(why) = self.fold_row(win, old, other, kits) {
                    dropped[slot] = Some(NotKept {
                        row: other,
                        key: old.id.key,
                        why,
                    });
                    slot += 1;
                }
                self.rows[other] = None;
            }
        }
        self.rows[row] = Some(Row { id, placed: true });
        give(
            PartBytes::parse(win.bytes()).ok().as_ref(),
            kits,
            row,
            &id,
            &|_| true,
        );
        dropped
    }

    /// The effect of row `row` leaves. Its values stay in the row (a clear or a copy of a kit follows the row). Safe to repeat.
    pub(crate) fn leave(&mut self, row: usize) {
        if let Some(r) = self.rows[row].as_mut() {
            r.placed = false;
        }
    }

    /// Before a save: the values of the rows whose effect is placed, or of those whose effect left (`placed`), go into the part under their key. Every effect is handled: each entry
    /// is written whole or left as it was, and the result names the effects that were not kept (the part is saved with what fits; the caller must tell the user). Bytes that are not a
    /// part this code reads are reported as `Foreign` and not changed. Safe to repeat: the same state gives the same bytes.
    pub(crate) fn collect_rows<W: PartWindow>(
        &self,
        win: &mut W,
        kits: &dyn KitWords,
        placed: bool,
    ) -> Result<Unsaved, Foreign> {
        PartBytes::parse(win.bytes())?;
        let mut unsaved = [None; MAX_FX];
        for (row, r) in self.rows.iter().enumerate() {
            if let Some(r) = r.filter(|r| r.placed == placed) {
                if let Err(why) = self.fold_row(win, r, row, kits) {
                    unsaved[row] = Some(NotKept {
                        row,
                        key: r.id.key,
                        why,
                    });
                }
            }
        }
        Ok(unsaved)
    }

    /// The stock loader ran in place on the project kits that `ran` selects (Reload kit, Reload pattern, the undo of a paste, a project decode): each row's effect gets the saved values of
    /// those kits, else the entry's defaults, else its own. The scratch kit and kits past the project are left to the init hook. The part is read once.
    pub(crate) fn reloaded<W: PartWindow>(
        &self,
        win: &W,
        kits: &mut dyn KitWords,
        ran: &dyn Fn(usize) -> bool,
    ) {
        let part = PartBytes::parse(win.bytes()).ok();
        let kit = |k: usize| k < PROJECT_KITS && ran(k);
        for (row, r) in self.rows.iter().enumerate() {
            if let Some(r) = r {
                give(part.as_ref(), kits, row, &r.id, &kit);
            }
        }
    }
}

#[cfg(test)]
mod tests;
