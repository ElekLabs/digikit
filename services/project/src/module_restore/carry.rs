//! `ModuleRestore` over a reload: the list, the entry it is at and how far, so a restore that was under way goes on in the new copy.
use super::*;
use crate::carry::{CarryIn, CarryOut};

impl ModuleRestore {
    /// The most bytes `export` writes.
    pub(crate) const EXPORT_MAX: usize =
        2 + 2 + 1 + ID_MAX + 1 + 4 + 1 + MODULE_PATH_MAX + 1 + 4 + 4 + 4 + 1 + 1;

    pub(crate) fn export(&self, now: u32, out: &mut CarryOut) {
        out.u16(self.total);
        out.u16(self.at);
        out.u8(self.entry.as_bytes().len() as u8);
        out.bytes(self.entry.as_bytes());
        match self.step {
            Step::Next => out.u8(0),
            Step::Queue => out.u8(1),
            Step::Running => out.u8(2),
            Step::Waiting { .. } => out.u8(3),
        }
        out.deadline(
            now,
            match self.step {
                Step::Waiting { until } => until,
                _ => now,
            },
        );
        out.u8(self.file.as_bytes().len() as u8);
        out.bytes(self.file.as_bytes());
        out.u8(self.card_tries);
        out.u32(self.epoch);
        out.u32(self.slot);
        out.u32(self.own);
        out.u8(self.again as u8);
        out.u8(self.quiet as u8);
    }

    pub(crate) fn import(&mut self, now: u32, from: &mut CarryIn) -> Option<()> {
        let total = from.u16()?;
        let at = from.u16()?;
        let entry_len = from.u8()? as usize;
        let entry = if entry_len == 0 {
            ModuleId::EMPTY
        } else {
            ModuleId::new(from.bytes(entry_len)?)?
        };
        let tag = from.u8()?;
        let until = from.deadline(now)?;
        let len = from.u8()? as usize;
        let file = ModulePath::new(from.bytes(len)?)?;
        let card_tries = from.u8()?;
        let (epoch, slot) = (from.u32()?, from.u32()?);
        let own = from.u32()?;
        let (again, quiet) = (from.flag()?, from.flag()?);
        if at > total {
            return None;
        }
        self.step = match tag {
            0 => Step::Next,
            1 => Step::Queue,
            2 => Step::Running,
            3 => Step::Waiting { until },
            _ => return None,
        };
        self.total = total;
        self.entry = entry;
        self.at = at;
        self.file = file;
        self.card_tries = card_tries;
        self.epoch = epoch;
        self.slot = slot;
        self.own = own;
        self.again = again;
        self.quiet = quiet;
        Some(())
    }

    /// Nothing to restore, as at the start.
    pub(crate) fn start_empty(&mut self) {
        *self = ModuleRestore::new();
    }
}
