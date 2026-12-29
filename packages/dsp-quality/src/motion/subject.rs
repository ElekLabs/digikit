//! A module on a rig, as the baseline sees it: knobs, sounds, and a render from a fresh state.

use super::{knob::Knob, stimulus::Stimulus};

/// What happens during one render. Knobs other than the moved one stay at their defaults.
pub(super) struct Drive<'a> {
    pub(super) blocks: usize,
    /// The moved knob and its value at each block.
    pub(super) moved: Option<(usize, &'a [f64])>,
    pub(super) triggers: &'a [usize],
    /// The block at which the input ends: a release for a machine, silence for an effect.
    pub(super) end: Option<usize>,
}

impl Drive<'_> {
    /// The new value of the moved knob at block `k`, when it changes there.
    pub(super) fn change(&self, k: usize) -> Option<(usize, f64)> {
        let (knob, values) = self.moved?;
        (k == 0 || values[k] != values[k - 1]).then(|| (knob, values[k]))
    }
}

pub(super) trait Subject: Sync {
    fn knobs(&self) -> &[Knob];
    fn stimuli(&self) -> &[Stimulus];
    /// The output channels.
    fn render(&self, stimulus: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String>;
}
