//! What the output audio did since it was last asked: how much of it there was and how loud it got.

/// Interleaved stereo samples and their peak since the last `take`.
#[derive(Default)]
pub struct PcmActivity {
    samples: u64,
    peak: f32,
}

impl PcmActivity {
    pub fn add(&mut self, pcm: &[f32]) {
        self.samples += pcm.len() as u64;
        for sample in pcm {
            self.peak = self.peak.max(sample.abs());
        }
    }

    /// `(interleaved samples, peak)` since the last call, and start over.
    pub fn take(&mut self) -> (u64, f32) {
        let taken = (self.samples, self.peak);
        *self = Self::default();
        taken
    }
}
