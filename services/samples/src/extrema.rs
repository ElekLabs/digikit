//! The counting every peak view shares: a column holds the lowest and highest PCM16 value of the frames that fall in it, every channel of a frame counts, and zero is part of
//! every column (a column starts at `[0, 0]`). The overview (`store_pool/overview.rs`, columns of equal frame width) and the window (columns that split a frame range in equal
//! parts, `fold_window`) differ only in which column a frame falls in. The adapter's window step (`spp_window_feed`, `runtime/platform/sample-pool/src/cf/pool_peaks.h`) has the
//! same rule for a column of a window: frame `f` of a window of `frames` frames from `first` is in column `(f - first) * columns / frames`.

/// Widen `pair` (`[min, max]`) by `value`.
pub(crate) fn widen(pair: &mut [i16; 2], value: i16) {
    pair[0] = pair[0].min(value);
    pair[1] = pair[1].max(value);
}

/// The columns of a window being folded, from one frame on. The edge of a column is kept without a 64 bit division: `n * frames = whole * columns + rest`, and the first
/// frame of column `n` is `first + whole + (rest > 0)` (`first + ceil(n * frames / columns)`); the next column adds `frames / columns` to `whole` and `frames % columns` to
/// `rest`.
pub(crate) struct Fold {
    first: u32,
    frames: u32,
    columns: u32,
    step: u32,
    carry: u32,
    whole: u32,
    rest: u32,
    col: u32,
    /// The next frame to fold.
    at: u32,
}

impl Fold {
    /// Fold the window of `frames` frames from `first` into `columns` columns, from frame `at` on. `None`: no column, no frame, or `at` outside the window.
    pub(crate) fn new(first: u32, frames: u32, columns: u32, at: u32) -> Option<Self> {
        if columns == 0 {
            return None;
        }
        Self::with_edges(
            first,
            frames,
            columns,
            frames / columns,
            frames % columns,
            at,
        )
    }

    /// Fold the window of `frames` frames from `first` into columns of `width` frames each (the last one may be shorter: `frames.div_ceil(width)` of them), from frame `at` on: the
    /// columns of an overview.
    pub(crate) fn by_width(first: u32, frames: u32, width: u32, at: u32) -> Option<Self> {
        if width == 0 {
            return None;
        }
        Self::with_edges(first, frames, frames.div_ceil(width), width, 0, at)
    }

    fn with_edges(
        first: u32,
        frames: u32,
        columns: u32,
        step: u32,
        carry: u32,
        at: u32,
    ) -> Option<Self> {
        if columns == 0 || frames == 0 || at < first || at - first >= frames {
            return None;
        }
        let mut fold = Fold {
            first,
            frames,
            columns,
            step,
            carry,
            whole: step,
            rest: carry,
            col: 0,
            at,
        };
        fold.seek();
        Some(fold)
    }

    fn end(&self) -> u32 {
        self.first + self.whole + u32::from(self.rest > 0)
    }

    /// Move to the column the next frame is in.
    fn seek(&mut self) {
        while self.at >= self.end() && self.col + 1 < self.columns {
            self.whole += self.step;
            self.rest += self.carry;
            if self.rest >= self.columns {
                self.rest -= self.columns;
                self.whole += 1;
            }
            self.col += 1;
        }
    }

    /// Fold the next frames into `out` (`columns` pairs). `bytes` is their big-endian PCM16, `channels` values to a frame; a frame past the end of the window is ignored. The frames of
    /// one column are folded in one pass over their values (the column's pair is read and written once), not one frame at a time.
    pub(crate) fn feed(&mut self, out: &mut [[i16; 2]], bytes: &[u8], channels: usize) {
        let stride = 2 * channels;
        let mut rest = &bytes[..bytes.len() - bytes.len() % stride];
        while !rest.is_empty() {
            let window_end = self.first + self.frames;
            if self.at >= window_end {
                return;
            }
            self.seek();
            // the last column takes every frame up to the end of the window; another one ends at its own edge
            let stop = if self.col + 1 == self.columns {
                window_end
            } else {
                self.end().min(window_end)
            };
            let n = ((stop - self.at) as usize).min(rest.len() / stride);
            let (head, tail) = rest.split_at(n * stride);
            let pair = &mut out[self.col as usize];
            let (mut low, mut high) = (pair[0], pair[1]);
            for value in head.as_chunks::<2>().0 {
                let value = i16::from_be_bytes(*value);
                if value < low {
                    low = value;
                }
                if value > high {
                    high = value;
                }
            }
            *pair = [low, high];
            self.at += n as u32;
            rest = tail;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
