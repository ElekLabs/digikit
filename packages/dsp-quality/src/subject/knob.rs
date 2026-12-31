//! A knob of a module as declared: its range and the grid a turn of it moves on.

/// A machine knob whose range holds no more positions than this is a choice (a wave, a mode, a sample slot), not a continuum.
const MOST_CHOICES: f64 = 16.0;

#[derive(Clone, Debug)]
pub(crate) struct Knob {
    pub(crate) name: String,
    /// The name on the screen, where a declaration has one.
    pub(crate) short: Option<String>,
    pub(crate) lo: f64,
    pub(crate) hi: f64,
    pub(crate) default: f64,
    /// One turn of the encoder: 256 in a machine word, 1/127 of the range of an effect parameter.
    pub(crate) grid: f64,
    /// Nothing declares this yet: see [`Knob::chooses`].
    pub(crate) stepped: bool,
    /// Words for one step of the knob as a test file writes it: 256 for a machine, 1 for an effect.
    pub(crate) unit: f64,
    /// It is on the TUNE knob of the device.
    pub(crate) stock_tune: bool,
}

impl Knob {
    /// Recognised by its name, as nothing declares it.
    pub(crate) fn pitch(&self) -> bool {
        let name = self.name.to_lowercase();
        ["tune", "pitch", "shift"]
            .iter()
            .any(|word| name.contains(word))
    }

    /// Recognised as a choice: the word is latched at note-on, or the range holds few positions.
    pub(crate) fn chooses(latched: bool, lo: f64, hi: f64, grid: f64) -> bool {
        latched || (hi - lo) / grid <= MOST_CHOICES
    }

    /// The value at `position` (0 at the minimum, 1 at the maximum), on the grid.
    pub(crate) fn at(&self, position: f64) -> f64 {
        let steps = ((self.hi - self.lo) * position.clamp(0.0, 1.0) / self.grid).round();
        (self.lo + steps * self.grid).min(self.hi)
    }
}
