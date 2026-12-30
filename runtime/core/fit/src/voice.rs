//! The voice rule: what one voice of a machine of ours takes of the DSP load.
//!
//! A voice of ours costs its machine and the adapter around it, and takes the place of a stock voice that the headroom already counts as busy. So
//! the units it claims of the voices' pool (`machines.voice_cost`) are `max(0, cost + adapter - replaced)`, where `cost` is what the module's file
//! says. The pool counts the largest claim for every voice, so the load is `voices x max(0, max(cost) + adapter - replaced)`, and nothing with no
//! machine. `adapter` and `replaced` are values of the device (`devices/cycle-factors.json`, in the generated profile under [`ADAPTER_KEY`] and
//! [`REPLACED_KEY`]). Whoever reads a claim from a file passes it through [`claimed`].

/// The `name_hash` of the profile key of the adapter's cost for one voice.
pub const ADAPTER_KEY: u32 = dkheader::name_hash("dsp_voice_adapter");
/// The `name_hash` of the profile key of the credit for the stock voice that one voice of ours replaces.
pub const REPLACED_KEY: u32 = dkheader::name_hash("dsp_replaced_voice");

/// The rule this code runs, as a system package says it of itself (CAPACITY, byte 21 of the `core.dsp_cost` entry; a package before it sends 0): claims on
/// the voices' pool carry the voice terms. A later rule takes the next number.
pub const VOICE_RULE: u8 = 1;

/// What one voice of a machine of ours costs beside the machine itself, in DSP instructions per block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceTerms {
    adapter: u32,
    replaced: u32,
}

impl VoiceTerms {
    /// No adapter and no replaced voice.
    pub const NONE: VoiceTerms = VoiceTerms::new(0, 0);

    pub const fn new(adapter: u32, replaced: u32) -> VoiceTerms {
        VoiceTerms { adapter, replaced }
    }

    /// The terms of the device whose profile values are `limits` (`name_hash` of the key, value), sorted by hash; 0 for a key it lacks.
    pub fn of_profile(limits: &[(u32, u32)]) -> VoiceTerms {
        let value = |key: u32| {
            limits
                .iter()
                .find(|&&(k, _)| k == key)
                .map_or(0, |&(_, v)| v)
        };
        VoiceTerms::new(value(ADAPTER_KEY), value(REPLACED_KEY))
    }

    /// What a voice whose machine costs `cost` claims of the voices' pool; 0 stays 0 (no machine, or one that was not measured).
    pub fn claim(self, cost: u32) -> u32 {
        if cost == 0 {
            0
        } else {
            cost.saturating_add(self.adapter)
                .saturating_sub(self.replaced)
        }
    }

    /// The largest machine cost whose claim, counted for `voices` voices, stays within `headroom`.
    pub fn ceiling(self, voices: u32, headroom: u32) -> u32 {
        (headroom / voices.max(1))
            .saturating_add(self.replaced)
            .saturating_sub(self.adapter)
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
