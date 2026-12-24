//! `ShapeLog`: the log records of trig shaping, the one place the service writes them. The kinds are the registry's (`[[log.kind]]` of `sdk/sdk.toml`, `dkrt_sdk::logk`); a record names the
//! module by the first 12 characters of its id in three words, as `MOD_LOAD` does, so `dklog` shows the name.
//!
//! Both records come from task context (the UI pass, a module's call), never from the interrupt.
use crate::shaping::claim_conflict::ClaimConflict;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::logk;

/// Characters of a module id a record carries.
const NAME_BYTES: usize = 12;

pub struct ShapeLog;

impl ShapeLog {
    /// `claimer` asked for a track that `conflict` says another module owns (`E_CLAIMED`): `SEQ_CLAIM_REFUSED` with the track, the owner's record and its name, from the claimer (error level).
    pub fn claim_refused<C: CoreApi>(core: &C, claimer: u8, conflict: &ClaimConflict) {
        let [a, b, c] = Self::name_words(core, conflict.owner());
        // SAFETY: a plain log call with a registered kind
        unsafe {
            core.log(
                logk::SEQ_CLAIM_REFUSED,
                logk::F_ERROR | Self::source(claimer),
                [conflict.track(), u32::from(conflict.owner()), a, b, c],
            )
        }
    }

    /// The owner of `track` published masks that came after their pass began: `late` of them now (`StepMasks::late_counts`). `SEQ_MASK_LATE` with the track, the count and the owner's name,
    /// from the owner (warn level).
    pub fn mask_late<C: CoreApi>(core: &C, track: u32, owner: u8, late: u32) {
        let [a, b, c] = Self::name_words(core, owner);
        // SAFETY: a plain log call with a registered kind
        unsafe {
            core.log(
                logk::SEQ_MASK_LATE,
                1 << logk::LEVEL_SHIFT | Self::source(owner),
                [track, late, a, b, c],
            )
        }
    }

    fn source(module: u8) -> u16 {
        u16::from(module) << logk::SOURCE_SHIFT
    }

    /// The first 12 characters of module `owner`'s id as three big-endian words (zeros for no module, NUL padded).
    fn name_words<C: CoreApi>(core: &C, owner: u8) -> [u32; 3] {
        let mut bytes = [0u8; NAME_BYTES];
        if owner != 0 {
            // SAFETY: `module_name` is a NUL-terminated string; at most `NAME_BYTES` are read and the read stops at the NUL
            unsafe {
                let name = core.module_name(owner);
                for (i, slot) in bytes.iter_mut().enumerate() {
                    let b = *name.add(i);
                    if b == 0 {
                        break;
                    }
                    *slot = b;
                }
            }
        }
        let word =
            |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        [word(0), word(4), word(8)]
    }
}

#[cfg(test)]
mod tests;
