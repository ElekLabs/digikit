//! A `dk_glyph` (`sdk/include/dk/design/glyph.h`) as the service reads it, and the frame a parameter value picks.

/// The widest glyph the blit takes: the knob cell is 26 columns wide.
pub const MAX_WIDTH: usize = 64;

pub const KIND_STATIC: u8 = 0;
pub const KIND_VALUE: u8 = 1;
pub const KIND_STATES: u8 = 2;

/// The byte of a `dk_glyph` that holds its kind (`KIND_*`).
pub const OFF_KIND: usize = 2;

/// Offsets of the C struct: four bytes (`w`, `h`, `kind`, `range`), three `u16` counts and a reserved `u16`, then the three pointers.
#[cfg(target_pointer_width = "32")]
const OFF_FRAME_COUNT: usize = 4;
#[cfg(target_pointer_width = "32")]
const OFF_VALUE_COUNT: usize = 6;
#[cfg(target_pointer_width = "32")]
const OFF_STATE_COUNT: usize = 8;
#[cfg(target_pointer_width = "32")]
const OFF_FRAMES: usize = 12;
#[cfg(target_pointer_width = "32")]
const OFF_VALUE_MAP: usize = 16;

/// One glyph: its size, kind and the columns of its frames (`frames[f * w + x]`, one `u32` a column, bit 31 is row 0), with the map of a value glyph.
#[derive(Clone, Copy, Debug)]
pub struct Shape<'a> {
    w: u8,
    h: u8,
    kind: u8,
    frames: &'a [u32],
    frame_count: u16,
    value_map: &'a [u16],
    state_count: u16,
}

impl<'a> Shape<'a> {
    pub fn new(
        w: u8,
        h: u8,
        kind: u8,
        frames: &'a [u32],
        frame_count: u16,
        value_map: &'a [u16],
        state_count: u16,
    ) -> Option<Shape<'a>> {
        let ok = (1..=MAX_WIDTH).contains(&(w as usize))
            && (1..=32).contains(&h)
            && frame_count != 0
            && frames.len() >= frame_count as usize * w as usize;
        ok.then_some(Shape {
            w,
            h,
            kind,
            frames,
            frame_count,
            value_map,
            state_count,
        })
    }

    /// Whether `addr` can hold a `dk_glyph`: a module that passes none (a NULL pointer) has no glyph, and address 0 is never read.
    pub fn is_address(addr: u32) -> bool {
        addr != 0
    }

    /// The glyph at `addr` in a module's image (a `dk_glyph` it passed to the builder call); `None` when it is empty or has a size the blit does not take. Only on the ColdFire,
    /// where an address is 32 bits.
    ///
    /// # Safety
    /// `addr` is a `dk_glyph` of a loaded module, its arrays as long as its counts say, valid for `'a`.
    #[cfg(target_pointer_width = "32")]
    pub unsafe fn read(addr: u32) -> Option<Shape<'a>> {
        if !Self::is_address(addr) {
            return None;
        }
        let p = addr as usize as *const u8;
        let half = |off: usize| u16::from_be_bytes([*p.add(off), *p.add(off + 1)]);
        let word = |off: usize| {
            u32::from_be_bytes([
                *p.add(off),
                *p.add(off + 1),
                *p.add(off + 2),
                *p.add(off + 3),
            ])
        };
        let (w, h, kind) = (*p, *p.add(1), *p.add(OFF_KIND));
        let (frames, map) = (word(OFF_FRAMES) as usize, word(OFF_VALUE_MAP) as usize);
        let (fc, vc) = (half(OFF_FRAME_COUNT), half(OFF_VALUE_COUNT));
        if frames == 0 || w == 0 || w as usize > MAX_WIDTH {
            return None;
        }
        let frames = core::slice::from_raw_parts(frames as *const u32, fc as usize * w as usize);
        let value_map = if map == 0 {
            &[][..]
        } else {
            core::slice::from_raw_parts(map as *const u16, vc as usize)
        };
        Shape::new(w, h, kind, frames, fc, value_map, half(OFF_STATE_COUNT))
    }

    /// A host build has no module image to read.
    ///
    /// # Safety
    /// Never reads.
    #[cfg(not(target_pointer_width = "32"))]
    pub unsafe fn read(_addr: u32) -> Option<Shape<'a>> {
        None
    }

    pub fn width(&self) -> u32 {
        self.w as u32
    }
    pub fn height(&self) -> u32 {
        self.h as u32
    }

    /// The columns of frame `f` (clamped to the last frame).
    pub fn columns(&self, f: usize) -> &'a [u32] {
        let f = f.min(self.frame_count as usize - 1);
        &self.frames[f * self.w as usize..(f + 1) * self.w as usize]
    }

    /// The frame for a parameter value `raw` of the range `min..=max` (raw is the knob unit times 256, as the firmware's cell paint passes it).
    ///
    /// - static: frame 0;
    /// - value: sample `i` of the map's `n` entries is the value `min + (max - min) * i / (n - 1)` (a unipolar glyph spans the range from 0 to 1, a bipolar one from -1 to 1:
    ///   the same positions), so the nearest sample picks `value_map[i]`; a glyph with no map spreads its frames the same way;
    /// - states: state `i` is the knob unit `i` above the minimum.
    pub fn frame(&self, raw: i32, min: i32, max: i32) -> usize {
        let last = |n: usize| n.saturating_sub(1) as i64;
        let (raw, min, max) = (raw as i64, min as i64, max as i64);
        let span = (max - min).max(1);
        let along = (raw - min).clamp(0, span);
        match self.kind {
            KIND_VALUE => {
                let n = self.value_map.len();
                if n > 1 {
                    let i = ((along * last(n) + span / 2) / span) as usize;
                    self.value_map[i] as usize
                } else if n == 1 {
                    self.value_map[0] as usize
                } else {
                    ((along * last(self.frame_count as usize) + span / 2) / span) as usize
                }
            }
            KIND_STATES => {
                let states = (self.state_count as usize).max(1);
                (((raw - min).max(0) + 128) / 256).min(last(states)) as usize
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests;
