//! The voice rule: what the voices of our machines add to the DSP load.
//!
//! A voice of ours costs its machine and the adapter around it, and takes the place of a stock voice. So `voices` voices add
//! `voices * max(0, voice_max + adapter - replaced)` instructions per block, where `voice_max` is the largest per-voice cost of the selected
//! machines. With no machine (`voice_max` 0) they add nothing. `adapter` and `replaced` are values of the device (`devices/cycle-factors.json`,
//! in the generated profile under [`ADAPTER_KEY`] and [`REPLACED_KEY`]).

/// The profile key of the adapter's cost for one voice.
pub const ADAPTER_KEY: &str = "dsp_voice_adapter";
/// The profile key of the credit for the stock voice that one voice of ours replaces.
pub const REPLACED_KEY: &str = "dsp_replaced_voice";

/// What one voice of a machine of ours costs beside the machine itself, in DSP instructions per block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceTerms {
    adapter: u16,
    replaced: u16,
}

impl VoiceTerms {
    /// No adapter and no replaced voice: the plain `voices * voice_max`.
    pub const NONE: VoiceTerms = VoiceTerms::new(0, 0);

    pub const fn new(adapter: u16, replaced: u16) -> VoiceTerms {
        VoiceTerms { adapter, replaced }
    }

    /// The terms of the device whose profile values are `limits` (`name_hash` of the key, value), sorted by hash; 0 for a key it lacks.
    pub fn of_profile(limits: &[(u32, u32)]) -> VoiceTerms {
        let value = |key: &str| {
            let hash = dkheader::name_hash(key);
            limits
                .binary_search_by_key(&hash, |&(k, _)| k)
                .ok()
                .map_or(0, |i| limits[i].1.min(u16::MAX as u32) as u16)
        };
        VoiceTerms::new(value(ADAPTER_KEY), value(REPLACED_KEY))
    }

    /// What `voices` voices add, when the largest per-voice cost of the selected machines is `voice_max` (saturating).
    pub fn load(self, voices: u32, voice_max: u32) -> u32 {
        if voice_max == 0 {
            return 0;
        }
        voice_max
            .saturating_add(u32::from(self.adapter))
            .saturating_sub(u32::from(self.replaced))
            .saturating_mul(voices)
    }

    /// The largest per-voice machine cost whose [`load`](VoiceTerms::load) stays within `headroom`.
    pub fn ceiling(self, voices: u32, headroom: u32) -> u32 {
        (headroom / voices.max(1))
            .saturating_add(u32::from(self.replaced))
            .saturating_sub(u32::from(self.adapter))
    }
}

#[cfg(test)]
mod tests;
