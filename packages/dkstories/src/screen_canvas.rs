//! The host canvas of a screen story: the whole display of the device's `[screen]` size, drawn on directly with the digikit fonts. The firmware gives a tool view such a canvas (the page canvas of a
//! machine is 99 x 53 and has its own, `render.rs`); a story that places itself on the screen (a side panel, the search bar) is drawn here so its rows are the screen's rows.
//! The calls follow the contract of sdk/include/dk/platform/canvas.h: the origin is the top-left pixel, rectangles are inclusive and clipped, a text is drawn only when its box meets the canvas and a character only when
//! its box lies wholly between the left and the right edge.
use crate::c_canvas::Target;
use crate::font::{Font, Fonts};
use crate::image::Image;

pub struct ScreenCanvas<'a> {
    width: i32,
    height: i32,
    /// one byte per pixel, top row first
    pixels: Vec<u8>,
    fonts: &'a Fonts,
}

impl<'a> ScreenCanvas<'a> {
    pub fn new(width: usize, height: usize, fonts: &'a Fonts) -> Self {
        ScreenCanvas {
            width: width as i32,
            height: height as i32,
            pixels: vec![0; width * height],
            fonts,
        }
    }
    pub fn into_image(self) -> Image {
        Image {
            width: self.width as usize,
            height: self.height as usize,
            pixels: self.pixels,
        }
    }
    fn set(&mut self, x: i32, y: i32, on: bool) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            self.pixels[(y * self.width + x) as usize] = on as u8;
        }
    }
    fn font(&self, id: u32) -> &'a Font {
        if id == 1 {
            &self.fonts.large
        } else {
            &self.fonts.small
        }
    }
}

impl Target for ScreenCanvas<'_> {
    fn width(&self) -> u32 {
        self.width as u32
    }
    fn height(&self) -> u32 {
        self.height as u32
    }
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        let (xa, xb) = (x0.min(x1).max(0), x0.max(x1).min(self.width - 1));
        let (ya, yb) = (y0.min(y1).max(0), y0.max(y1).min(self.height - 1));
        for y in ya..=yb {
            for x in xa..=xb {
                self.set(x, y, color != 0);
            }
        }
    }
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (xa, xb) = (x0.min(x1).max(0), x0.max(x1).min(self.width - 1));
        let (ya, yb) = (y0.min(y1).max(0), y0.max(y1).min(self.height - 1));
        for y in ya..=yb {
            for x in xa..=xb {
                let i = (y * self.width + x) as usize;
                self.pixels[i] ^= 1;
            }
        }
    }
    fn frame_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        self.fill_rect(x0, y0, x1, y0, color);
        if y1 > y0 {
            self.fill_rect(x0, y1, x1, y1, color);
        }
        if y1 - y0 >= 2 {
            self.fill_rect(x0, y0 + 1, x0, y1 - 1, color);
            if x1 > x0 {
                self.fill_rect(x1, y0 + 1, x1, y1 - 1, color);
            }
        }
    }
    fn text_in(&mut self, x: i32, y: i32, font: u32, text: &[u8]) {
        let font = self.font(font);
        let text = &text[..text.len().min(32)];
        let w = font.text_width(text);
        if x >= self.width || y >= self.height || (x < 0 && x + w <= 0) || y + font.height() <= 0 {
            return;
        }
        for (left, columns) in font.place(x, text) {
            if left < 0 || left + columns.len() as i32 > self.width {
                continue;
            }
            for (i, &column) in columns.iter().enumerate() {
                for r in 0..font.height() {
                    if column >> (31 - r) & 1 != 0 {
                        self.set(left + i as i32, y + r, true);
                    }
                }
            }
        }
    }
    fn text_width_in(&mut self, font: u32, text: &[u8]) -> i32 {
        self.font(font).text_width(&text[..text.len().min(32)])
    }
    fn blit(&mut self, columns: &[u32], height: u32, x: i32, y: i32) {
        if height == 0 || height > 32 {
            return;
        }
        for (i, &column) in columns.iter().enumerate() {
            for r in 0..height as i32 {
                if column >> (31 - r) & 1 != 0 {
                    self.set(x + i as i32, y + r, true);
                }
            }
        }
    }
    fn text_height_in(&mut self, font: u32) -> i32 {
        self.font(font).height()
    }
}
