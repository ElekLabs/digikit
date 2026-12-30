use super::page::{NativePage, ENCODERS};
use super::view::View;

/// `dk_page_state` (sdk/include/dk/page/page.h), the page's own data next to the canvas: `version`, `size`, `track`, `params[8]`, `word_count`, `word_values[8]`, `level`, `word_steps[8]`.
/// `size` is the size of the C struct, 116 bytes.
///
/// The byte offsets below are the layout. `tests/fixtures/modules/native-page/src/frame-layout.h` repeats them and the fixture module (C) asserts them against the struct
/// at compile time (`_Static_assert` on `sizeof` and `offsetof`); `tests` checks the header against these constants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    track: u32,
    params: [i32; ENCODERS],
    word_count: u32,
    word_values: [i32; 8],
    level: i32,
    word_steps: [i32; 8],
}

pub const STATE_VERSION: u32 = 1;
pub const OFF_VERSION: usize = 0;
pub const OFF_SIZE: usize = 4;
pub const OFF_TRACK: usize = 8;
pub const OFF_PARAMS: usize = 12;
pub const OFF_WORD_COUNT: usize = 44;
pub const OFF_WORD_VALUES: usize = 48;
pub const OFF_LEVEL: usize = 80;
pub const OFF_WORD_STEPS: usize = 84;
pub const STATE_BYTES: usize = 116;

impl State {
    /// The state a page shows: PARAM values by encoder position, the level and the word snapshot, read in the C order (parameters, level, words).
    pub(super) fn read(view: &impl View, page: &NativePage, track: u32) -> Self {
        let mut f = State {
            track,
            params: [0; ENCODERS],
            word_count: page.word_codes().len() as u32,
            word_values: [0; 8],
            level: 0,
            word_steps: [0; 8],
        };
        for b in page.bindings().iter().filter(|b| b[0] == 1) {
            f.params[b[2] as usize] = view.value(b[1]);
        }
        f.level = view.value(page.level_code());
        for (i, &code) in page.word_codes().iter().enumerate() {
            f.word_values[i] = view.value(code);
            f.word_steps[i] = page.word_step(i) as i32;
        }
        f
    }
    pub fn track(&self) -> u32 {
        self.track
    }
    pub fn params(&self) -> &[i32; ENCODERS] {
        &self.params
    }
    pub fn word_count(&self) -> u32 {
        self.word_count
    }
    pub fn word_values(&self) -> &[i32; 8] {
        &self.word_values
    }
    pub fn level(&self) -> i32 {
        self.level
    }
    pub fn word_steps(&self) -> &[i32; 8] {
        &self.word_steps
    }

    /// The state as the ColdFire lays it out in memory (big endian).
    pub fn to_bytes(&self) -> [u8; STATE_BYTES] {
        let mut out = [0u8; STATE_BYTES];
        let mut put = |at: usize, v: u32| out[at..at + 4].copy_from_slice(&v.to_be_bytes());
        put(OFF_VERSION, STATE_VERSION);
        put(OFF_SIZE, STATE_BYTES as u32);
        put(OFF_TRACK, self.track);
        for (i, p) in self.params.iter().enumerate() {
            put(OFF_PARAMS + 4 * i, *p as u32);
        }
        put(OFF_WORD_COUNT, self.word_count);
        for (i, w) in self.word_values.iter().enumerate() {
            put(OFF_WORD_VALUES + 4 * i, *w as u32);
        }
        put(OFF_LEVEL, self.level as u32);
        for (i, s) in self.word_steps.iter().enumerate() {
            put(OFF_WORD_STEPS + 4 * i, *s as u32);
        }
        out
    }
}

#[cfg(test)]
mod tests;
