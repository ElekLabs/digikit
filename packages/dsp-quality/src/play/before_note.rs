//! The blocks that a voice with a delay puts out before a note. They are not part of the play, and obey its rules.

#[cfg(test)]
mod tests;

pub(super) struct BeforeNote {
    /// The step of the note.
    pub(super) step: usize,
    /// The first block of the note in the output.
    pub(super) at: usize,
    pub(super) heard: Vec<[f32; 64]>,
}

impl BeforeNote {
    pub(super) fn silent(&self) -> bool {
        self.heard.iter().flatten().all(|&x| x == 0.0)
    }

    /// The fault of these blocks. `refill` is what came out with other memory contents. `rest` is what the voice puts
    /// out there without the note; there is none before the first note, and silent blocks need none.
    pub(super) fn fault(&self, refill: &Self, rest: Option<&[[f32; 64]]>) -> Option<String> {
        let bits = |blocks: &[[f32; 64]]| {
            blocks
                .iter()
                .flatten()
                .map(|x| x.to_bits())
                .collect::<Vec<_>>()
        };
        let why = if bits(&self.heard) != bits(&refill.heard) {
            "depends on what was in memory before the note"
        } else if self.silent() || rest.is_some_and(|rest| bits(rest) == bits(&self.heard)) {
            return None;
        } else if self.step == 0 {
            "is not silent"
        } else {
            "is neither silent nor the rest of the note before"
        };
        Some(format!(
            "the block before the note at block {}: it {why}",
            self.at
        ))
    }
}
