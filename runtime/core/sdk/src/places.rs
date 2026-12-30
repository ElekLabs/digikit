//! Where each parameter of a machine is on a device: the one rule, of the machines service and of the packer. A place follows from the parameters before it, so a parameter
//! declared last never moves another one, and a saved sound keeps its values.

/// The place of one parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A knob position of the track.
    Knob(u8),
    /// A word of the sound with no knob position.
    Word(u8),
}

/// The places a device gives one machine: the knob positions for module parameters, then the words with no knob position (none on most devices, and none for a machine
/// that plays the stock sample, which those words hold). `level` is the knob position that is the track's level, None where no knob is.
pub struct Places<'a> {
    knobs: &'a [u32],
    level: Option<u32>,
    words: &'a [u8],
    taken: u32,
}

impl<'a> Places<'a> {
    pub fn new(knobs: &'a [u32], level: Option<u32>, words: &'a [u8]) -> Places<'a> {
        Places {
            knobs,
            level,
            words,
            taken: 0,
        }
    }

    /// The place of the next parameter: the first free knob position, then the first free word. One that `keeps_level` passes the level's knob by. None: the device
    /// has no free place for it.
    pub fn take(&mut self, keeps_level: bool) -> Option<Place> {
        let knobs = self.knobs.len();
        for i in 0..knobs + self.words.len() {
            if self.taken & (1 << i) != 0 {
                continue;
            }
            let place = match self.knobs.get(i) {
                Some(&k) if keeps_level && self.level == Some(k) => continue,
                Some(&k) => Place::Knob(k as u8),
                None => Place::Word(*self.words.get(i - knobs)?),
            };
            self.taken |= 1 << i;
            return Some(place);
        }
        None
    }
}

#[cfg(test)]
mod tests;
