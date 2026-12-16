use crate::ViewportReading;

/// The raw word of the last position: START and END words run from 0 to this.
pub const WORD_FULL: u32 = 0x7f00;

/// The largest zoom step (16 doublings).
const STEPS_MAX: u32 = 128;

/// Q8 ratio of the eight steps of a doubling: 256 * 2^(i/8).
const EIGHTH: [u16; 8] = [256, 279, 304, 332, 362, 395, 431, 470];

/// The zoom and scroll of a sample view: which part of a sample of `frames` frames a plot of `width` columns shows, and which of the two markers (START, END) the zoom and the scroll
/// follow. Owns the first visible frame, the zoom step and the active marker. The caller owns the value (28 bytes, all zero is a valid, empty one) and passes the sample length, the plot
/// width and the two markers (frames) at each call. Integer arithmetic only; it knows no service, device or parameter.
///
/// - Zoom step `z` is the ratio 2^(z/8): step 0 shows the whole sample, the last step one frame per column. The zoom keeps the active marker at its place in the plot; a marker outside
///   the view is brought to the centre.
/// - The active marker is START when the page is entered, then the marker that was changed last (START when both changed at once).
/// - When the active marker leaves the view the view follows by the distance it moved past the edge, so the marker stays at the edge. A move larger than the view centres the marker.
/// - A new sample length or plot width resets the view to the whole sample and START.
///
/// The view is `first ..= first + span`, so a marker at the end of the sample (frame `frames`) is inside it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SampleViewport {
    frames: u32,
    width: u32,
    first: u32,
    step: u32,
    start: u32,
    end: u32,
    end_active: u32,
}

impl SampleViewport {
    /// A viewport that has seen no sample (all zero).
    pub const fn new() -> SampleViewport {
        SampleViewport {
            frames: 0,
            width: 0,
            first: 0,
            step: 0,
            start: 0,
            end: 0,
            end_active: 0,
        }
    }

    /// The frame a START or END word stands for in a sample of `frames` frames: `frames * word / 0x7f00`, the word taken whole (not its high byte).
    pub fn frame_of_word(frames: u32, word: u32) -> u32 {
        fraction(frames, word.min(WORD_FULL), WORD_FULL)
    }

    /// The page is entered: START is the active marker and is brought into the view (to the centre when it is outside). A sample or width that differs from the last call resets
    /// the view first.
    pub fn enter(&mut self, frames: u32, width: u32, start: u32, end: u32) {
        if !self.fit(frames, width, start, end) {
            self.start = start;
            self.end = end;
            self.end_active = 0;
            self.bring_in(start);
        }
    }

    /// Takes the markers at a draw: the marker that differs from the last call becomes the active one (START when both differ) and the view follows it. A sample or width that
    /// differs from the last call resets the view. Repeating a call with the same inputs changes nothing.
    pub fn sync(&mut self, frames: u32, width: u32, start: u32, end: u32) -> ViewportReading {
        if !self.fit(frames, width, start, end) {
            let (marker, before) = if start != self.start {
                (Some(0), self.start)
            } else if end != self.end {
                (Some(1), self.end)
            } else {
                (None, 0)
            };
            self.start = start;
            self.end = end;
            if let Some(end_active) = marker {
                self.end_active = end_active;
                self.follow(self.marker(), before);
            }
        }
        self.reading()
    }

    /// Turns the zoom by `delta` steps (clamped from the whole sample to one frame per column), keeping the active marker at its place in the plot. It uses the sample and width of
    /// the last call; before any call it does nothing.
    pub fn zoom(&mut self, delta: i32) {
        if self.frames == 0 {
            return;
        }
        let (first, span) = (self.first, self.span());
        let step = (self.step as i32).saturating_add(delta).clamp(0, self.last_step() as i32);
        self.step = step as u32;
        let new_span = self.span();
        let at = self.marker();
        let offset = if at >= first && at - first <= span {
            fraction(at - first, new_span, span)
        } else {
            new_span / 2
        };
        self.first = self.fit_first(at.saturating_sub(offset));
    }

    /// The view as of the last call.
    pub fn reading(&self) -> ViewportReading {
        let span = self.span();
        ViewportReading {
            first: self.first,
            span,
            end_active: self.end_active,
            ratio_q8: if span == 0 {
                256
            } else {
                fraction(self.frames, 256, span)
            },
            word_per_column: if span == 0 || self.width == 0 {
                1
            } else {
                (fraction(WORD_FULL, span, self.frames) / self.width).max(1)
            },
        }
    }

    /// Resets to the whole sample at START when the sample or width differs from the last call, and takes the markers; false when nothing changed.
    fn fit(&mut self, frames: u32, width: u32, start: u32, end: u32) -> bool {
        if frames == self.frames && width == self.width {
            return false;
        }
        *self = SampleViewport {
            frames,
            width,
            start,
            end,
            ..SampleViewport::new()
        };
        true
    }

    /// The frame of the active marker.
    fn marker(&self) -> u32 {
        if self.end_active == 1 {
            self.end
        } else {
            self.start
        }
    }

    /// The visible frames at the zoom step: the sample over the ratio, never fewer than one frame per column.
    fn span(&self) -> u32 {
        fraction(self.frames, 256, ratio_q8(self.step)).max(self.least())
    }

    /// The fewest frames the view shows: one for each column (one at all while the width is 0).
    fn least(&self) -> u32 {
        self.frames.min(self.width.max(1))
    }

    /// The step at which the view shows one frame per column.
    fn last_step(&self) -> u32 {
        let least = self.least();
        (0..STEPS_MAX)
            .find(|&z| fraction(self.frames, 256, ratio_q8(z)) <= least)
            .unwrap_or(STEPS_MAX)
    }

    /// `first` held to the sample: the view stays inside `0 ..= frames`.
    fn fit_first(&self, first: u32) -> u32 {
        first.min(self.frames - self.span())
    }

    /// Centres the view on `at` when it is outside.
    fn bring_in(&mut self, at: u32) {
        let span = self.span();
        if at < self.first || at - self.first > span {
            self.first = self.fit_first(at.saturating_sub(span / 2));
        }
    }

    /// Moves the view so the marker `at`, moved from `before`, is inside it: at the edge it left by, or at the centre after a move larger than the view.
    fn follow(&mut self, at: u32, before: u32) {
        let span = self.span();
        if at >= self.first && at - self.first <= span {
            return;
        }
        if at.abs_diff(before) > span {
            self.bring_in(at);
        } else if at < self.first {
            self.first = self.fit_first(at);
        } else {
            self.first = self.fit_first(at - span);
        }
    }
}

/// The Q8 ratio of zoom step `z`: 256 * 2^(z/8).
fn ratio_q8(z: u32) -> u32 {
    (EIGHTH[(z % 8) as usize] as u32) << (z / 8)
}

/// `value * n / d` without a 64-bit product: halves `value` and `d` while the remainder part would overflow.
fn fraction(mut value: u32, n: u32, mut d: u32) -> u32 {
    while n != 0 && value % d > u32::MAX / n && d > 1 {
        value >>= 1;
        d >>= 1;
    }
    (value / d) * n + (value % d) * n / d
}

#[cfg(test)]
mod tests;
