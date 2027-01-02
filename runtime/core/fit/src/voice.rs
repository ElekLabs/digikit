//! The voice rule: what one voice of a machine of ours takes of the DSP load.
//!
//! A voice of ours costs its machine and the adapter around it, and takes the place of a stock voice that the headroom already counts as busy. So
//! the units it claims of the voices' pool (`machines.voice_cost`) are `max(0, cost + adapter - replaced)`, where `cost` is what the module's file
//! says. The pool counts the largest claim for every voice, so the load is `voices x max(0, max(cost) + adapter - replaced)`, and nothing with no
//! machine. `adapter` and `replaced` are values of the device (`devices/cycle-factors.json`); the claim uses only their difference, which the generated
//! profile carries under [`OFFSET_KEY`]. Whoever reads a claim from a file passes it through [`claimed`].

/// The `name_hash` of the profile key of `adapter - replaced` ([`VoiceTerms::offset`], two's complement).
pub const OFFSET_KEY: u32 = dkheader::name_hash("dsp_voice_offset");

/// What one voice of a machine of ours takes beside the machine itself, in DSP instructions per block: `adapter - replaced`, which is all the rule uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceTerms {
    offset: i32,
}

impl VoiceTerms {
    /// No adapter and no replaced voice.
    pub const NONE: VoiceTerms = VoiceTerms::of_offset(0);

    pub const fn new(adapter: u32, replaced: u32) -> VoiceTerms {
        VoiceTerms::of_offset(adapter as i32 - replaced as i32)
    }

    /// The terms of which the difference `adapter - replaced` is given, as a system package reports them.
    pub const fn of_offset(offset: i32) -> VoiceTerms {
        VoiceTerms { offset }
    }

    /// `adapter - replaced`, as a system package reports its terms (CAPACITY, `core.dsp_cost`); 0 is a package with no terms.
    pub fn offset(self) -> i32 {
        self.offset
    }

    /// The terms of the device whose profile values are `limits` (`name_hash` of the key, value); none for a profile without the key.
    pub fn of_profile(limits: &[(u32, u32)]) -> VoiceTerms {
        let offset = limits
            .iter()
            .find(|&&(k, _)| k == OFFSET_KEY)
            .map_or(0, |&(_, v)| v);
        VoiceTerms::of_offset(offset as i32)
    }

    /// What a voice whose machine costs `cost` claims of the voices' pool; 0 stays 0 (no machine, or one that was not measured).
    pub fn claim(self, cost: u32) -> u32 {
        if cost == 0 {
            0
        } else {
            cost.saturating_add_signed(self.offset)
        }
    }

    /// The largest machine cost whose claim, counted for `voices` voices, stays within `headroom`.
    pub fn ceiling(self, voices: u32, headroom: u32) -> u32 {
        (headroom / voices.max(1)).saturating_add_signed(-self.offset)
    }
}

/// What the claim of `units` on the pool (`owner`, `name`), as a file states it, takes on the device of `limits`: a claim on the voices' pool carries the
/// device's voice terms, every other claim is as stated. The ledger, the menu's scan and `patchkit fit` all pass claims through this.
#[inline(never)]
pub fn claimed(limits: &[(u32, u32)], owner: u32, name: u32, units: u32) -> u32 {
    if (owner, name) == dkheader::POOL_DSP_COST_VOICE {
        VoiceTerms::of_profile(limits).claim(units)
    } else {
        units
    }
}

#[cfg(test)]
mod tests;
