//! The values of the effects in the rows: which effect's values each row holds, and the rules that move them between the kits and the project's part (docs/design/digikit-project.md
//! section 9).
//!
//! Values belong to an effect's identity, not to the row. The kits' arrays hold the values of the effect in each row, placed or parked (its effect left, and the values stay where
//! they are, so a clear or a copy of a kit follows the row). The part holds the values of every other effect, and the saved state of these.
use super::identity::Identity;
use super::kit_words::{KitWords, Words, ALL_KITS, PROJECT_KITS};
use super::part_bytes::{Entry, PartBytes};
use super::part_entry::{fold, Refusal};
use super::part_window::PartWindow;
use crate::image::WORDS;
use dkrt_abi::dsp::MAX_FX;

/// A fold was refused, so the values of the effect with this key were not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NotKept {
    pub(crate) key: u32,
    pub(crate) why: Refusal,
}

/// A save could not bring the part up to date: the row whose fold was refused. The entries before it are written, the others are as they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    pub(crate) row: usize,
    pub(crate) key: u32,
    pub(crate) why: Refusal,
}

/// Which effect's values each row holds, and whether that effect is placed. The only state; the kits and the part are given to each verb.
pub(crate) struct RowValues {
    rows: [Option<Identity>; MAX_FX],
    placed: [bool; MAX_FX],
}

fn give_defaults<K: KitWords>(kits: &mut K, row: usize, kit: usize, d: &Words) {
    for (w, v) in d.iter().enumerate().take(WORDS) {
        kits.set(kit, row, w, *v);
    }
}

fn give_listed<K: KitWords>(
    kits: &mut K,
    row: usize,
    kit: usize,
    e: &Entry,
    mask: u8,
    values: &[u8],
) {
    for w in 0..WORDS {
        kits.set(kit, row, w, e.word(mask, values, w));
    }
}

/// The values of `key` into kit `only`, or into all kits: the entry's saved values, the entry's defaults for the others, else `id`'s defaults.
fn give<K: KitWords>(part: &[u8], kits: &mut K, row: usize, id: &Identity, only: Option<usize>) {
    let part = PartBytes::parse(part).ok();
    let entry = part.and_then(|p| p.find(id.key).1);
    let defaults = entry.map_or(id.defaults, |e| e.defaults());
    let range = only.map_or(0..ALL_KITS, |k| k..k + 1);
    for kit in range.clone() {
        give_defaults(kits, row, kit, &defaults);
    }
    if let Some(e) = entry {
        for (kit, mask, values) in e.kits().filter(|(k, _, _)| range.contains(k)) {
            give_listed(kits, row, kit, &e, mask, values);
        }
    }
}

impl RowValues {
    /// No row holds values yet.
    pub(crate) const fn new() -> Self {
        RowValues {
            rows: [None; MAX_FX],
            placed: [false; MAX_FX],
        }
    }

    /// The key of the effect whose values row `row` holds (placed or parked).
    pub(crate) fn key(&self, row: usize) -> Option<u32> {
        self.rows.get(row).copied().flatten().map(|i| i.key)
    }

    /// A project image was installed (load, restart, power-on, clear, new project): every placed effect gets its saved values in all kits and the scratch kit, else its defaults. A row
    /// without a placed effect forgets its values: they belonged to the earlier project, and the new one's kits were just made. Safe to repeat.
    pub(crate) fn installed<W: PartWindow, K: KitWords>(
        &mut self,
        win: &W,
        kits: &mut K,
        placed: &[Option<Identity>; MAX_FX],
    ) {
        for (row, p) in placed.iter().enumerate() {
            self.rows[row] = *p;
            self.placed[row] = p.is_some();
            if let Some(id) = p {
                give(win.bytes(), kits, row, id, None);
            }
        }
    }

    /// The effect `id` is placed in row `row`. The same effect as the row holds: its values stay. Another one: the values of the row go into the part under their own key first, then
    /// `id` gets its saved values in all kits (else its defaults). A refused fold drops the values with them: the caller says so, by name. A parked row that holds `id` too is folded
    /// and cleared the same way, so one effect's values are in one place. Safe to repeat.
    pub(crate) fn arrive<W: PartWindow, K: KitWords>(
        &mut self,
        win: &mut W,
        kits: &mut K,
        row: usize,
        id: Identity,
    ) -> [Option<NotKept>; 2] {
        let mut dropped = [None; 2];
        self.placed[row] = true;
        if self.key(row) == Some(id.key) {
            self.rows[row] = Some(id);
            return dropped;
        }
        let mut slot = 0;
        for other in 0..MAX_FX {
            let leaves = other == row || self.key(other) == Some(id.key);
            if let (true, Some(old)) = (leaves, self.rows[other]) {
                if let Err(why) = fold(win, &old, other, kits) {
                    dropped[slot] = Some(NotKept { key: old.key, why });
                    slot += 1;
                }
                if other != row {
                    self.rows[other] = None;
                    self.placed[other] = false;
                }
            }
        }
        self.rows[row] = Some(id);
        give(win.bytes(), kits, row, &id, None);
        dropped
    }

    /// The effect of row `row` leaves. Its values stay in the row (a clear or a copy of a kit follows the row). Safe to repeat.
    pub(crate) fn leave(&mut self, row: usize) {
        self.placed[row] = false;
    }

    /// Before a save: the values of every row, placed ones first, go into the part under their key. The first refusal stops it, with the row; the entries written before it stay
    /// (each entry is whole or as it was). Safe to repeat: the same state gives the same bytes.
    pub(crate) fn collect<W: PartWindow, K: KitWords>(
        &self,
        win: &mut W,
        kits: &K,
    ) -> Result<(), Refused> {
        for placed_first in [true, false] {
            for (row, id) in self.rows.iter().enumerate() {
                if let (true, Some(id)) = (self.placed[row] == placed_first, id) {
                    fold(win, id, row, kits).map_err(|why| Refused {
                        row,
                        key: id.key,
                        why,
                    })?;
                }
            }
        }
        Ok(())
    }

    /// The stock loader ran in place on project kit `kit` (Reload kit, Reload pattern, the undo of a paste): each row's effect gets the saved values of that kit, else the entry's
    /// defaults, else its own. The scratch kit and kits past the project are left to the init hook.
    pub(crate) fn reloaded<W: PartWindow, K: KitWords>(&self, win: &W, kits: &mut K, kit: usize) {
        if kit >= PROJECT_KITS {
            return;
        }
        for (row, id) in self.rows.iter().enumerate() {
            if let Some(id) = id {
                give(win.bytes(), kits, row, id, Some(kit));
            }
        }
    }
}

#[cfg(test)]
mod tests;
