//! The copy, once a block in the frame builder's interrupt: the raw words of the choices, over the smoother's output and its state.
use super::ChoiceWords;
use core::sync::atomic::Ordering::Relaxed;

impl ChoiceWords<'_> {
    /// Bring the choices of every track with a machine of ours whole: `input` is the raw rows that the smoother read, `output` the rows it wrote, `state` its filter
    /// (one value << 16 for each word), `types` what the hook gives for the machine types (`TrackType`). A track of any other machine is left as it is.
    ///
    /// # Safety
    /// The three arrays hold the rows of the layout that `take` was given.
    pub unsafe fn copy(
        &self,
        input: *const u16,
        output: *mut u16,
        state: *mut u32,
        types: *const u8,
    ) {
        // SAFETY: `take` stores a pointer to a static or nothing
        let Some(rows) = (unsafe { self.0.rows.load(Relaxed).as_ref() }) else {
            return;
        };
        let first = self.0.first.load(Relaxed);
        for track in 0..rows.tracks {
            let Some(machine) = rows.types.of(track, input.cast(), types) else {
                continue;
            };
            let Some(of_type) = self
                .0
                .words
                .get(u32::from(machine).wrapping_sub(first) as usize)
            else {
                continue;
            };
            let row = (track * rows.row_words + rows.header_words) as usize;
            for (half, words) in of_type.iter().enumerate() {
                let mut left = words.load(Relaxed);
                while left != 0 {
                    // the highest bit left: one instruction of the ColdFire (`ff1`)
                    let bit = 31 - left.leading_zeros();
                    left ^= 1 << bit;
                    let at = row + 32 * half + bit as usize;
                    let value = *input.add(at);
                    output.add(at).write_volatile(value);
                    state.add(at).write_volatile(u32::from(value) << 16);
                }
            }
        }
    }
}
