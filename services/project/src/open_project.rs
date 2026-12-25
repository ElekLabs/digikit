//! `OpenProject`: which project is open, as a pair of the slot and the live stamp, and what a newly recorded pair means for the live image.
//!
//! The stock setter is the last write of a load, so a pair that a hook records (the setter's, and the save exit's) is that of one project at one moment. The live stamp changes at every
//! load and at New, and never at a save, a save-as, a rename or an edit (findings 229 and 236). So one plain function ([`compare`]) says what a recorded pair means against the pair the
//! live image belongs to (`known`): nothing, a load (also of the same slot), no project open, or a save of the live project into another slot (also its first one). A stamp means
//! nothing across a restart: after a start without carry the pair is read once from the firmware, with or without a slot, and goes through the same function (`start_pair`).
use crate::carry::{CarryIn, CarryOut};

/// The value of a slot that is no slot (the stock setter's -1, the live mirror, anything past 127).
const NO_SLOT: u32 = u32::MAX;

/// A slot and the live stamp of one moment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pair {
    slot: u32,
    stamp: u32,
}

impl Pair {
    /// The pair of `slot` (a value past 127 is no slot) and `stamp`.
    pub fn new(slot: u32, stamp: u32) -> Pair {
        Pair {
            slot: if slot > 127 { NO_SLOT } else { slot },
            stamp,
        }
    }
    /// The slot, `None` for no project.
    pub fn slot(&self) -> Option<u32> {
        (self.slot != NO_SLOT).then_some(self.slot)
    }
    /// The slot as the setter's value (`u32::MAX` for no project).
    pub fn slot_value(&self) -> u32 {
        self.slot
    }
    pub fn stamp(&self) -> u32 {
        self.stamp
    }
}

/// What a recorded pair means for the live image.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    /// The same project, or no project at the first pair: nothing.
    Nothing,
    /// The project of this pair was loaded (another stamp and a slot: also the slot that is open), or is the first one the service sees.
    Loaded(Pair),
    /// No project is open: a New project (another stamp, no slot) or the setter's -1.
    Left(Pair),
    /// The same live project is now saved to this slot: the stamp stays, the slot is another or the first one it has. The save takes the image with it.
    SavedAs(Pair),
}

/// What `recorded` means against `known`, the pair the live image belongs to (`None`: no pair yet).
pub fn compare(known: Option<Pair>, recorded: Pair) -> Change {
    let Some(known) = known else {
        return if recorded.slot().is_some() {
            Change::Loaded(recorded)
        } else {
            Change::Nothing
        };
    };
    if recorded == known {
        Change::Nothing
    } else if recorded.slot().is_none() {
        Change::Left(recorded)
    } else if recorded.stamp != known.stamp {
        Change::Loaded(recorded)
    } else {
        Change::SavedAs(recorded)
    }
}

/// The pair the live image belongs to, and whether the start still waits to read the firmware's pair. All zero bytes are the initial state.
pub struct OpenProject {
    known: Option<Pair>,
    start_read: bool,
    /// The pair of the project whose data the live image holds (`None`: no project's). It follows `known` only where the image changes: an install, an adoption, and the empty
    /// image of a start in no slot.
    image: Option<Pair>,
    /// The pair of the last stock save, while the firmware's record of that slot may still hold the older stamp (it is refreshed seconds after the save). Not carried.
    saved: Option<Pair>,
}

impl OpenProject {
    pub const fn new() -> OpenProject {
        OpenProject {
            known: None,
            start_read: false,
            image: None,
            saved: None,
        }
    }

    /// The pair the live image belongs to.
    pub fn known(&self) -> Option<Pair> {
        self.known
    }

    /// The live stamp of the project whose data the image holds.
    pub fn image_stamp(&self) -> Option<u32> {
        self.image.map(|pair| pair.stamp)
    }

    /// The image of the project in `slot` was installed (`None`: the empty image of no slot). Its stamp is the recorded one unless a later load was recorded already: then the
    /// image is no project that can still be saved.
    pub fn image_installed(&mut self, slot: Option<u32>) {
        self.image = self.known.filter(|pair| pair.slot() == slot);
    }

    /// The image holds no project's data (a load failed).
    pub fn image_dropped(&mut self) {
        self.image = None;
    }

    /// The image goes with a save into `slot`: the same live project, so the same stamp (`stamp`: the save's, when the image had none).
    pub fn image_adopted(&mut self, slot: u32, stamp: Option<u32>) {
        self.image = self
            .image_stamp()
            .or(stamp)
            .map(|stamp| Pair::new(slot, stamp));
    }

    /// A pair a hook recorded: what it means, and the pair it replaces. The pair is known from now on, so a repeat of it (the save wrapper calls the setter again) is nothing.
    pub fn recorded(&mut self, pair: Pair) -> (Change, Option<Pair>) {
        let before = self.known;
        let change = compare(before, pair);
        self.known = Some(pair);
        if before.is_none() && change == Change::Nothing {
            self.image = self.known;
        }
        self.start_read = false;
        (change, before)
    }

    /// A start without carry has no hook call to wait for: the firmware's pair is read once (`start_pair`).
    pub fn wait_for_start_pair(&mut self) {
        self.start_read = true;
    }

    /// Is the firmware's pair still to be read for the start?
    pub fn wants_start_pair(&self) -> bool {
        self.start_read
    }

    /// The firmware's pair at the start, with the slot's record listed (`pair`): the same function as for a recorded pair.
    pub fn start_pair(&mut self, pair: Pair) -> Change {
        self.recorded(pair).0
    }

    /// The save exit's hook recorded `pair`: the newest fact about its slot.
    pub fn save_recorded(&mut self, pair: Pair) {
        if pair.slot().is_some() && pair.stamp != 0 {
            self.saved = Some(pair);
        }
    }

    /// The slots of `changed` (one bit each) were cleared or pasted over: what was saved into them is gone.
    pub fn slots_changed(&mut self, changed: &[u8; 16]) {
        let hit = |slot: u32| changed[(slot / 8) as usize] & (1 << (slot % 8)) != 0;
        if self.saved.and_then(|pair| pair.slot()).is_some_and(hit) {
            self.saved = None;
        }
    }

    /// The stamp a file of `slot` must have at a load, when the firmware's record of the slot holds `listed`: the stamp of the last save into the slot, until the record shows it.
    pub fn load_stamp(&mut self, slot: u32, listed: u32) -> u32 {
        let Some(saved) = self.saved.filter(|pair| pair.slot() == Some(slot)) else {
            return listed;
        };
        if listed == saved.stamp {
            self.saved = None;
        }
        saved.stamp
    }

    pub(crate) fn export(&self, out: &mut CarryOut) {
        out.u8(self.known.is_some() as u8);
        let known = self.known.unwrap_or(Pair::new(NO_SLOT, 0));
        out.u32(known.slot);
        out.u32(known.stamp);
        out.u8(self.start_read as u8);
        out.u8(self.image.is_some() as u8);
        let image = self.image.unwrap_or(Pair::new(NO_SLOT, 0));
        out.u32(image.slot);
        out.u32(image.stamp);
    }

    pub(crate) fn import(&mut self, from: &mut CarryIn) -> Option<()> {
        let have = from.flag()?;
        let slot = from.u32()?;
        let stamp = from.u32()?;
        self.known = have.then(|| Pair::new(slot, stamp));
        self.start_read = from.flag()?;
        let have = from.flag()?;
        let slot = from.u32()?;
        let stamp = from.u32()?;
        self.image = have.then(|| Pair::new(slot, stamp));
        Some(())
    }
}

impl Default for OpenProject {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
