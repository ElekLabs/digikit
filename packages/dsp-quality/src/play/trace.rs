//! What a play gave, block by block.

use super::before_note::BeforeNote;

#[derive(Default)]
pub(super) struct Trace {
    /// 32 samples of the left channel, then 32 of the right one.
    pub(super) output: Vec<[f32; 64]>,
    pub(super) input: Vec<[f32; 64]>,
    pub(super) instructions: Vec<u64>,
    /// The record word of a machine's voice: that it sounds, and the mark of its note-on.
    pub(super) active: Vec<u32>,
    /// The state words of a machine's voice.
    pub(super) cursor: Vec<Vec<Option<u32>>>,
    /// The word that a machine publishes for the screen.
    pub(super) playhead: Vec<u32>,
    /// The blocks of a machine before each of its notes, which are not in `output`.
    pub(super) before: Vec<BeforeNote>,
    /// The first block that broke a rule of every case.
    pub(super) implicit_failure: Option<String>,
}
