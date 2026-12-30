//! The host `Surface`: what the firmware's draw routines do to the page bitmap, over plane 0 of the clipped bitmap, with the digikit font in place of the ROM fonts.
use crate::font::{Font, Fonts};
use dkrt_svc_bitmap::glyph::{Blit, Stock as GlyphStock};
use dkrt_svc_machines::native_page::{invert_pixels, Surface, FONT_LARGE};

/// A `width` x `height` plane of two words a column (at most 64 rows), held by raw pointer, as the firmware's bitmap points at the planes: plane 0 of a `Clipped` for a page, a buffer of
/// the screen's size for a screen story; the owner keeps it alive and in place.
pub struct HostSurface<'a> {
    plane0: *mut u32,
    width: i32,
    height: i32,
    fonts: &'a Fonts,
}

impl<'a> HostSurface<'a> {
    /// # Safety
    /// `plane0` points at `2 * width` words (`height` at most 64) that outlive the surface and do not move.
    pub unsafe fn new(plane0: *mut u32, width: i32, height: i32, fonts: &'a Fonts) -> Self {
        HostSurface {
            plane0,
            width,
            height,
            fonts,
        }
    }
    /// `row` counts from the bottom.
    fn put(&mut self, x: i32, row: i32, on: bool) {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&row) {
            return;
        }
        let word = 2 * x as usize + row as usize / 32;
        let bit = 1u32 << (31 - row as usize % 32);
        // SAFETY: the word is inside the plane (checked above)
        unsafe {
            let w = self.plane0.add(word);
            *w = if on { *w | bit } else { *w & !bit };
        }
    }
    fn flip(&mut self, x: i32, row: i32) {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&row) {
            return;
        }
        // SAFETY: as in `put`
        unsafe {
            *self.plane0.add(2 * x as usize + row as usize / 32) ^= 1u32 << (31 - row as usize % 32)
        };
    }
    fn font(&self, id: u32) -> &'a Font {
        if id == FONT_LARGE {
            &self.fonts.large
        } else {
            &self.fonts.small
        }
    }
    /// `y` is the bottom row of the glyph box; the glyph pixels are ORed in, `bearing` rows lower as the firmware's text call draws them.
    fn draw(&mut self, font: &Font, x: i32, y: i32, text: &[u8]) {
        let y = y - font.bearing();
        for (left, columns) in font.place(x, text) {
            for (i, &column) in columns.iter().enumerate() {
                for r in 0..font.height() {
                    if column >> (31 - r) & 1 != 0 {
                        self.put(left + i as i32, y + font.height() - 1 - r, true);
                    }
                }
            }
        }
    }
}

impl GlyphStock for HostSurface<'_> {
    /// The rows of a glyph are turned upside down: bit 31 of a word is the bottom row `y`, the next bit the row above it.
    fn blit(&mut self, b: &Blit<'_>) {
        for (i, (&pixels, &mask)) in b.columns.iter().zip(b.mask).enumerate() {
            for bit in 0..32 {
                if mask >> bit & 1 != 0 {
                    self.put(b.x + i as i32, b.y + (31 - bit), pixels >> bit & 1 != 0);
                }
            }
        }
    }
}

impl Surface for HostSurface<'_> {
    fn text(&mut self, x: i32, y: i32, text: &[u8]) {
        self.draw(self.font(0), x, y, text);
    }
    fn text_large(&mut self, x: i32, y: i32, text: &[u8]) {
        self.draw(self.font(FONT_LARGE), x, y, text);
    }
    fn box_height(&mut self, font: u32) -> i32 {
        self.font(font).height()
    }
    fn text_width(&mut self, font: u32, text: &[u8]) -> i32 {
        self.font(font).text_width(text)
    }
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        for x in x0..=x1 {
            for row in y0..=y1 {
                self.put(x, row, color != 0);
            }
        }
    }
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        invert_pixels(x0, y0, x1, y1, |x, row| self.flip(x, row));
    }
}
