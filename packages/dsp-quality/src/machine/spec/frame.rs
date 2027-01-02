//! Where the DSP's copy of the frame holds the value of a machine's parameter.

use serde::Deserialize;

use super::Param;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// A knob position of the machine.
    Knob(u32),
    /// A word of the track's sound.
    Word(u32),
}

#[derive(Deserialize)]
pub(crate) struct Frame {
    base: u32,
    stride: u32,
    #[serde(default)]
    group: u32,
    #[serde(default)]
    gap: u32,
    /// The parameter table index of knob position 0.
    #[serde(default)]
    mirror_base: u32,
}

impl Frame {
    /// The halfword of the value at `place` of this voice.
    pub(crate) fn index(&self, voice: u32, place: Place) -> u32 {
        let start = self.base + self.stride * voice;
        match place {
            Place::Knob(knob) => {
                start + knob + knob.checked_div(self.group).unwrap_or(0) * self.gap
            }
            Place::Word(word) => start + word - self.mirror_base,
        }
    }

    /// The places of the voice row (word 14) of a machine with a parameter on a word of the sound, as the machines
    /// service records them (`voice_places`): nibble i is the knob position of parameter i, or 8 and up for the words
    /// between the first knob halfwords, 0xf past the last. 0 when every parameter is on a knob.
    pub(crate) fn row_places(&self, params: &[Param]) -> u32 {
        let own = || params.iter().filter(|p| !p.stock);
        if !own().any(|p| matches!(p.place, Place::Word(_))) {
            return 0;
        }
        own().enumerate().fold(u32::MAX, |places, (i, p)| {
            let at = p.voice_knob.unwrap_or_else(|| match p.place {
                Place::Knob(knob) => knob,
                Place::Word(word) => 8 + word - self.mirror_base - self.group,
            });
            let shift = 4 * i as u32;
            (places & !(0xf << shift)) | (at << shift)
        })
    }
}
