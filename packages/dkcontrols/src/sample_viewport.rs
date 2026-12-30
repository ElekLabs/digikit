use crate::{FrameWindow, ViewportFault, ViewportReading};

/// The size of the state in bytes, the first u16 of its header.
pub const STATE_SIZE: u16 = 32;
/// The layout version, the second u16 of the header. A state of a newer version is refused (`ViewportFault::NewerVersion`).
pub const STATE_VERSION: u16 = 2;

/// The raw word of the last position: START and END words run from 0 to this.
pub const WORD_FULL: u32 = 0x7f00;

/// The largest zoom step (16 doublings).
const STEPS_MAX: u32 = 128;

/// Q8 ratio of the eight steps of a doubling: 256 * 2^(i/8).
const EIGHTH: [u16; 8] = [256, 279, 304, 332, 362, 395, 431, 470];

/// The active marker: the value the C calls give (`dk_range_mark`).
const START: u32 = 0;
const END: u32 = 1;
const LOOP: u32 = 2;
/// No third marker was ever given.
const NO_LOOP: u32 = u32::MAX;

/// The zoom and scroll of a sample view: which part of a sample of `frames` frames a plot of `width` columns shows, and which of the markers (START, END and a third one, the loop
/// start) the zoom and the scroll follow. Owns the first visible frame, the zoom step and the active marker. The caller owns the value (32 bytes, all zero is a valid, empty one)
/// and passes the sample length, the plot width and the two markers (frames) at each call, and the third one by its own call. Integer arithmetic only; it knows no service, device or parameter.
///
/// The state starts with a header, `size` and `version` (each u16), that `new` writes (the C call `dk_sample_viewport_init`); every C call checks it, so a state that was never
/// initialised, or was written by a newer layout, is refused at once and not read as a view. There are no reserved words: a new field is a new version and a new size.
///
/// - Zoom step `z` is the ratio 2^(z/8): step 0 shows the whole sample, the last step one frame per column. The zoom keeps the active marker at its place in the plot; a marker outside
///   the view is brought to the centre.
/// - The active marker is START when the page is entered, then the marker that was changed last (START when START and END changed at once, and either of them before the third).
/// - The first third marker ever given is only taken; a later one that differs becomes the active marker. A reset keeps the last one given.
/// - When the active marker leaves the view the view follows by the distance it moved past the edge, so the marker stays at the edge. A move larger than the view centres the marker.
/// - A new sample length or plot width resets the view to the whole sample and START.
///
/// The view is `first ..= first + span`, so a marker at the end of the sample (frame `frames`) is inside it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleViewport {
    size: u16,
    version: u16,
    frames: u32,
    width: u16,
    step: u16,
    first: u32,
    start: u32,
    end: u32,
    third: u32,
    active: u32,
}

impl Default for SampleViewport {
    fn default() -> SampleViewport {
        SampleViewport::new()
    }
}

impl SampleViewport {
    /// An initialised viewport that has seen no sample.
    pub const fn new() -> SampleViewport {
        SampleViewport {
            size: STATE_SIZE,
            version: STATE_VERSION,
            frames: 0,
            width: 0,
            step: 0,
            first: 0,
            start: 0,
            end: 0,
            third: NO_LOOP,
            active: START,
        }
    }

    /// Is the header of this state one this layout can use? The version is read first, since a newer layout has a size of its own: version 0 (a state of all zeros, never initialised) is
    /// `Uninitialised`, a newer version is `NewerVersion`, and a state of an older version or smaller than this layout is `Uninitialised` too.
    pub fn check(&self) -> Result<(), ViewportFault> {
        if self.version < STATE_VERSION {
            Err(ViewportFault::Uninitialised)
        } else if self.version > STATE_VERSION {
            Err(ViewportFault::NewerVersion)
        } else if self.size < STATE_SIZE {
            Err(ViewportFault::Uninitialised)
        } else {
            Ok(())
        }
    }

    /// The frame a START or END word stands for in a sample of `frames` frames: `frames * word / 0x7f00`, the word taken whole (not its high byte).
    pub fn frame_of_word(frames: u32, word: u32) -> u32 {
        fraction(frames, word.min(WORD_FULL), WORD_FULL)
    }

    /// The page is entered: START is the active marker and is brought into the view (to the centre when it is outside). A sample or width that differs from the last call resets
    /// the view first.
    pub fn enter(&mut self, frames: u32, width: u32, start: u32, end: u32) {
        self.take(true, frames, width, start, end);
    }

    /// Takes the markers at a draw: the marker that differs from the last call becomes the active one (START when both differ) and the view follows it. A sample or width that
    /// differs from the last call resets the view. Repeating a call with the same inputs changes nothing.
    pub fn sync(&mut self, frames: u32, width: u32, start: u32, end: u32) -> ViewportReading {
        self.take(false, frames, width, start, end);
        self.reading()
    }

    /// Takes the third marker: one that differs from the last one becomes the active marker and the view follows it. Call it before `sync` or `enter` of the same draw.
    /// Before the first of those it does nothing.
    pub fn mark_loop(&mut self, frame: u32) {
        let before = core::mem::replace(&mut self.third, frame);
        if self.frames == 0 || before == NO_LOOP || before == frame {
            return;
        }
        self.active = LOOP;
        self.follow(frame, before, self.span());
    }

    /// `enter` (when `entering`) or `sync` without the reading: the one copy of the logic of both, which the C calls reach.
    pub(crate) fn take(&mut self, entering: bool, frames: u32, width: u32, start: u32, end: u32) {
        let width = width.min(u32::from(u16::MAX)) as u16;
        // A new sample or width resets to the whole sample at START and takes the markers.
        if frames != self.frames || width != self.width {
            *self = SampleViewport {
                frames,
                width,
                start,
                end,
                third: self.third,
                ..SampleViewport::new()
            };
            return;
        }
        let (marker, before) = if entering || start != self.start {
            (Some(START), self.start)
        } else if end != self.end {
            (Some(END), self.end)
        } else {
            (None, 0)
        };
        self.start = start;
        self.end = end;
        let Some(active) = marker else { return };
        self.active = active;
        let (at, span) = (self.marker(), self.span());
        if entering {
            self.bring_in(at, span);
        } else {
            self.follow(at, before, span);
        }
    }

    /// Turns the zoom by `delta` steps (clamped from the whole sample to one frame per column), keeping the active marker at its place in the plot. It uses the sample and width of
    /// the last call; before any call it does nothing.
    pub fn zoom(&mut self, delta: i32) {
        if self.frames == 0 {
            return;
        }
        let (first, span) = (self.first, self.span());
        self.step = u32::from(self.step)
            .saturating_add_signed(delta)
            .min(self.last_step()) as u16;
        let new_span = self.span();
        let at = self.marker();
        let offset = if at >= first && at - first <= span {
            fraction(at - first, new_span, span)
        } else {
            new_span / 2
        };
        self.first = self.fit_first(at.saturating_sub(offset), new_span);
    }

    /// The view as of the last call.
    pub fn reading(&self) -> ViewportReading {
        let span = self.span();
        ViewportReading {
            window: FrameWindow {
                first: self.first,
                span,
                columns: u32::from(self.width),
            },
            end_active: self.active,
            ratio_q8: if span == 0 {
                256
            } else {
                fraction(self.frames, 256, span)
            },
            word_per_column: if span == 0 || self.width == 0 {
                1
            } else {
                (fraction(WORD_FULL, span, self.frames) / u32::from(self.width)).max(1)
            },
        }
    }

    /// The frame of the active marker.
    fn marker(&self) -> u32 {
        match self.active {
            END => self.end,
            LOOP => self.third,
            _ => self.start,
        }
    }

    /// The visible frames at the zoom step: the sample over the ratio, never fewer than one frame per column.
    fn span(&self) -> u32 {
        self.span_at(u32::from(self.step)).max(self.least())
    }

    /// The visible frames at zoom step `z` before the one-frame-per-column floor.
    #[inline(never)]
    fn span_at(&self, z: u32) -> u32 {
        fraction(self.frames, 256, ratio_q8(z))
    }

    /// The fewest frames the view shows: one for each column (one at all while the width is 0).
    fn least(&self) -> u32 {
        self.frames.min(u32::from(self.width.max(1)))
    }

    /// The step at which the view shows one frame per column.
    fn last_step(&self) -> u32 {
        let least = self.least();
        (0..STEPS_MAX)
            .find(|&z| self.span_at(z) <= least)
            .unwrap_or(STEPS_MAX)
    }

    /// `first` held to the sample: the view of `span` frames stays inside `0 ..= frames`.
    fn fit_first(&self, first: u32, span: u32) -> u32 {
        first.min(self.frames - span)
    }

    /// Centres the view of `span` frames on `at` when it is outside.
    fn bring_in(&mut self, at: u32, span: u32) {
        if at < self.first || at - self.first > span {
            self.first = self.fit_first(at.saturating_sub(span / 2), span);
        }
    }

    /// Moves the view so the marker `at`, moved from `before`, is inside it: at the edge it left by, or at the centre after a move larger than the view.
    fn follow(&mut self, at: u32, before: u32, span: u32) {
        if at >= self.first && at - self.first <= span {
            return;
        }
        if at.abs_diff(before) > span {
            self.bring_in(at, span);
        } else if at < self.first {
            self.first = self.fit_first(at, span);
        } else {
            self.first = self.fit_first(at - span, span);
        }
    }
}

/// The Q8 ratio of zoom step `z`: 256 * 2^(z/8).
fn ratio_q8(z: u32) -> u32 {
    (EIGHTH[(z % 8) as usize] as u32) << (z / 8)
}

/// `value * n / d`, rounded down, exact, without a 64-bit product (`d >= 1`; the result is taken modulo 2^32, which the callers keep it under). The whole quotient `q = value / d` and the
/// remainder `r = value % d` are taken apart: `q * n` is one product, and `r * n / d` is built bit by bit of `n` from the top, doubling a quotient and a remainder that both stay below `d`
/// (a doubling that would pass 2^32 is compared as `rem >= d - rem`). It is the algorithm of the private `scale` in `runtime/apps/ui-components/src/frame_window.c`, step for step: one rule, two
/// spellings (the C file cannot call into this crate), and the tests of both compare it with the 64-bit product. One copy here: every caller reaches it by a call.
#[inline(never)]
fn fraction(value: u32, n: u32, d: u32) -> u32 {
    let (q, r) = (value / d, value % d);
    let (mut hi, mut rem) = (0u32, 0u32);
    let mut bit = 32 - n.leading_zeros();
    while bit > 0 {
        bit -= 1;
        // (hi, rem) = 2 * (hi, rem)
        let carry = rem >= d - rem;
        rem = if carry { rem - (d - rem) } else { rem + rem };
        hi = hi.wrapping_shl(1).wrapping_add(carry as u32);
        if (n >> bit) & 1 != 0 {
            // (hi, rem) += r
            let carry = r >= d - rem;
            rem = if carry { r - (d - rem) } else { rem + r };
            hi = hi.wrapping_add(carry as u32);
        }
    }
    q.wrapping_mul(n).wrapping_add(hi)
}

#[cfg(test)]
mod tests;
