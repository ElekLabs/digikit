//! What happens during one render.

/// Which inputs of an effect get the stimulus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Feed {
    #[default]
    Both,
    Left,
    Right,
}

#[derive(Default)]
pub(crate) struct Drive<'a> {
    pub(crate) blocks: usize,
    /// The value of each knob that does not move; the declared defaults when empty.
    pub(crate) settings: &'a [f64],
    /// The moved knob and its value at each block.
    pub(crate) moved: Option<(usize, &'a [f64])>,
    pub(crate) triggers: &'a [usize],
    /// Release a machine's note 2 blocks before each later trigger, as a sequencer does between two notes.
    pub(crate) gate: bool,
    /// The notes of the triggers, in turn; the note of the stimulus when empty.
    pub(crate) notes: &'a [u32],
    /// The block at which the input ends: a release for a machine, silence for an effect.
    pub(crate) end: Option<usize>,
    pub(crate) feed: Feed,
}

impl Drive<'_> {
    /// The new value of the moved knob at block `k`, when it changes there.
    pub(crate) fn change(&self, k: usize) -> Option<(usize, f64)> {
        let (knob, values) = self.moved?;
        (k == 0 || values[k] != values[k - 1]).then(|| (knob, values[k]))
    }
}
