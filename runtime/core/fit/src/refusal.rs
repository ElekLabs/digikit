//! [`Refusal`]: why this runtime and device do not load a card file, read from its header words.

/// The reason a file is not compatible (`DkrtScan` without `SCAN_COMPAT`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Built for a runtime version that this one does not load; the header's word.
    Runtime(u32),
    /// Its DSP code is another device's.
    Device,
}

impl Refusal {
    /// `word` reads the header word at a byte offset (none on a read error), `device` is this device's number (0: unknown) and `accepts` the loader's rule for the
    /// runtime word. A file that is no `.dkm`, or cannot be read, is not refused: the boot then names the real reason.
    pub fn of(
        mut word: impl FnMut(u32) -> Option<u32>,
        device: u32,
        accepts: impl Fn(u32) -> bool,
    ) -> Option<Refusal> {
        if word(dkheader::H_MAGIC) != Some(dkheader::MAGIC) {
            return None;
        }
        if let Some(runtime) = word(dkheader::H_RUNTIME) {
            if !accepts(runtime) {
                return Some(Refusal::Runtime(runtime));
            }
        }
        let (off, size) = (word(dkheader::H_DSP_OFF)?, word(dkheader::H_DSP_SIZE)?);
        if size == 0 {
            return None;
        }
        let dsp_device = word(off.wrapping_add(dkheader::DSP_H_DEVICE))?;
        (dsp_device != device && device != 0).then_some(Refusal::Device)
    }
}
