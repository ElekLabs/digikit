//! `SkipClaims`: who wants which tracks silent, one 16-bit skip mask per consumer.
//!
//! A consumer first opens a row (the handle `dk_sequencer_open` gives out), then sets its mask. The row belongs to the module that opened it: when the module unloads the service
//! releases it (`Provider::detach`), so a module never leaves a track silent behind it. The mask the
//! interrupt reads is the union of every claim (a track is skipped while any consumer holds it): the one combining rule of the Silence stage.
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_CONTRACT, E_DECL_FULL, REC_CEIL};

/// Consumers that can hold claims at once: one row for each module record, so no module meets a full table.
pub const HOLDERS: usize = REC_CEIL;

#[derive(Clone, Copy)]
struct Claim {
    /// The consumer (module record + 1); 0 is a free row.
    consumer: u8,
    mask: u16,
}

const FREE: Claim = Claim {
    consumer: 0,
    mask: 0,
};

pub struct SkipClaims {
    rows: [Claim; HOLDERS],
}

impl Default for SkipClaims {
    fn default() -> Self {
        Self::new()
    }
}

impl SkipClaims {
    pub const fn new() -> SkipClaims {
        SkipClaims {
            rows: [FREE; HOLDERS],
        }
    }

    /// Give `consumer` a row (idempotent: it keeps the row and its mask it already has). `E_DECL_FULL` when every row is taken.
    pub fn open(&mut self, consumer: u8) -> Result<(), Status> {
        if consumer == 0 || self.rows.iter().any(|r| r.consumer == consumer) {
            return Ok(());
        }
        let row = self
            .rows
            .iter_mut()
            .find(|r| r.consumer == 0)
            .ok_or(E_DECL_FULL)?;
        *row = Claim { consumer, mask: 0 };
        Ok(())
    }

    /// `consumer` skips exactly the tracks of `mask` (bit `t` for track `t`; 0 skips none), replacing its earlier mask. `E_CONTRACT` when `consumer` has no row (a bad handle).
    pub fn set(&mut self, consumer: u8, mask: u16) -> Result<(), Status> {
        let row = self
            .rows
            .iter_mut()
            .find(|r| r.consumer == consumer && consumer != 0)
            .ok_or(E_CONTRACT)?;
        row.mask = mask;
        Ok(())
    }

    /// Close `consumer`'s row and drop its mask (idempotent).
    pub fn release(&mut self, consumer: u8) {
        for row in self.rows.iter_mut().filter(|r| r.consumer == consumer) {
            *row = FREE;
        }
    }

    /// The tracks any consumer skips.
    pub fn combined(&self) -> u16 {
        self.rows.iter().fold(0, |all, r| all | r.mask)
    }
}

#[cfg(test)]
mod tests;
