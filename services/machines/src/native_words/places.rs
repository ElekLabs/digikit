//! Where each parameter of a machine is: the one rule, for every device.

/// The place of one parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A knob position of the track.
    Knob(u8),
    /// A word of the sound with no knob position.
    Word(u8),
}

/// The places a device gives a machine: its knob positions for module parameters in order, the knob position that is the track's level, and the words with no knob
/// position (none on most devices, and none for a machine that plays the stock sample, which those words hold).
pub struct Places<'a> {
    pub knobs: &'a [u32],
    pub level_knob: u32,
    pub words: &'a [u8],
}

impl Places<'_> {
    /// The place of parameter `n` (from 0) of a machine with `count` parameters; None: the device has no place for it.
    ///
    /// A machine that fits the knob positions keeps them all in order. A machine with more takes the words before the level's position, so that the level stays the
    /// last thing a machine gives away.
    pub fn of(&self, count: usize, n: usize) -> Option<Place> {
        if count <= self.knobs.len() || self.words.is_empty() {
            return self.knobs.get(n).map(|&k| Place::Knob(k as u8));
        }
        // the knobs but the level's, then the words, then the level's
        let (mut left, mut level) = (n, None);
        for &k in self.knobs {
            if k == self.level_knob {
                level = Some(Place::Knob(k as u8));
            } else if left == 0 {
                return Some(Place::Knob(k as u8));
            } else {
                left -= 1;
            }
        }
        match self.words.get(left) {
            Some(&w) => Some(Place::Word(w)),
            None => level.filter(|_| left == self.words.len()),
        }
    }
}

#[cfg(test)]
mod tests;
