//! `MuteClaims`: which module holds which tracks muted, and the mask they add up to.
//!
//! A mute belongs to the module that asked for it: when the module unloads the service releases its claim (`Provider::detach`), so a fixture or a tool that mutes a track never leaves
//! it silent. The mask the interrupt reads is the merge of every claim (a track is muted while any module holds it).
use crate::track_mute::TrackMute;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_DECL_FULL;

/// Modules that can hold mutes at once.
pub const HOLDERS: usize = 8;

#[derive(Clone, Copy)]
struct Claim {
    /// The consumer (module record + 1); 0 is a free row.
    holder: u8,
    mute: TrackMute,
}

const FREE: Claim = Claim {
    holder: 0,
    mute: TrackMute::new(),
};

pub struct MuteClaims {
    rows: [Claim; HOLDERS],
}

impl Default for MuteClaims {
    fn default() -> Self {
        Self::new()
    }
}

impl MuteClaims {
    pub const fn new() -> MuteClaims {
        MuteClaims {
            rows: [FREE; HOLDERS],
        }
    }

    /// `holder` mutes or unmutes `track` for itself. `E_RANGE` for a track outside the mask (`TrackMute::check`, before a row is taken), `E_DECL_FULL` when `holder` is new and every row is taken.
    pub fn set(&mut self, holder: u8, track: u32, muted: bool) -> Result<(), Status> {
        TrackMute::check(track)?;
        let at = match self.rows.iter().position(|r| r.holder == holder) {
            Some(at) => at,
            None if !muted => return Ok(()),
            None => self
                .rows
                .iter()
                .position(|r| r.holder == 0)
                .ok_or(E_DECL_FULL)?,
        };
        let row = &mut self.rows[at];
        row.holder = holder;
        if muted {
            row.mute.mute(track)?;
        } else {
            row.mute.unmute(track)?;
        }
        if row.mute.is_empty() {
            *row = FREE;
        }
        Ok(())
    }

    /// Drop everything `holder` holds (idempotent).
    pub fn release(&mut self, holder: u8) {
        for row in self.rows.iter_mut().filter(|r| r.holder == holder) {
            *row = FREE;
        }
    }

    /// The tracks any holder mutes.
    pub fn merged(&self) -> TrackMute {
        let mut all = TrackMute::new();
        for row in &self.rows {
            all.merge(&row.mute);
        }
        all
    }
}

#[cfg(test)]
mod tests;
