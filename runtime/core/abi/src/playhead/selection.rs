//! The one owner of "which track's playhead the voices publish": one word per block carries one track, so the page that shows a track says which. Each selection has a generation
//! (two bits) that the audio host writes into every word it hands back, so the owner can tell the answer for this selection from the word of an earlier one.
use super::{generation_of, GENERATIONS, TRACKS};

/// The selected track, or none, and the generation of the selection. Selecting the same track again, or clearing when none is selected, changes nothing.
///
/// A new selection takes the next generation. The link holds one word, made a few blocks ago at most, and that word carries the generation of the selection it was made for; a new
/// generation is safe only while it differs from every generation that may be on the link, that is, the last one seen there and every one handed out since (`lag` of them). With four
/// generations the owner hands out three without a word of the current one coming back (`can_advance`); the fourth waits. Generation 0 and the empty selection are the state of a link that
/// was never asked. A link that answers nothing is `None` in `observe`, which is not an answer of generation 0 (word 0).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Selection {
    track: Option<u32>,
    generation: u32,
    /// Generations handed out since the link last showed the current one.
    lag: u32,
}

impl Selection {
    pub const fn new() -> Self {
        Selection {
            track: None,
            generation: 0,
            lag: 0,
        }
    }

    /// Publish the playhead of `track`. Returns whether the selection changed; a track past `TRACKS` is refused (false, nothing changes). The caller checks `can_advance` first.
    pub fn select(&mut self, track: u32) -> bool {
        if track >= TRACKS || self.track == Some(track) {
            return false;
        }
        self.track = Some(track);
        self.generation = (self.generation + 1) % GENERATIONS;
        self.lag += 1;
        true
    }

    /// Publish nothing. Returns whether the selection changed. The generation stays: no voice publishes, and the next selection takes the next one.
    pub fn clear(&mut self) -> bool {
        self.track.take().is_some()
    }

    pub fn selected(&self) -> Option<u32> {
        self.track
    }

    /// The generation of the selection.
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// Whether a new selection may take the next generation: not while the next one is the last the link showed or one handed out since.
    pub fn can_advance(&self) -> bool {
        self.lag < GENERATIONS - 1
    }

    /// What the link answered (a host answers only after it has taken the last selection): a word of the current generation says the link has seen
    /// this selection, so every earlier word is gone. With nothing selected the link writes no word at all, and any answer says the same: what the
    /// record holds is the stock firmware's. `None` (no answer) says nothing.
    pub fn observe(&mut self, answer: Option<u32>) {
        if answer.is_some_and(|word| self.track.is_none() || generation_of(word) == self.generation)
        {
            self.lag = 0;
        }
    }

    /// The word the audio hosts are told: the track + 1 in the low bits (0 when none is selected, no voice publishes) and the generation in bits 29 and 30, where the hosts put it into
    /// the words they hand back.
    pub fn wire(&self) -> u32 {
        let track = match self.track {
            Some(t) => t + 1,
            None => 0,
        };
        track | (self.generation << super::GENERATION_SHIFT)
    }
}
