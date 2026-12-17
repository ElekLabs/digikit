//! The host screen: a 1-bit buffer of the device's screen size that the clipped page bitmap is composited onto, as the firmware's canvas is.
use dkrt_svc_machines::native_page::{Clipped, Stock, HEIGHT};

pub struct Screen {
    width: usize,
    height: usize,
    /// one byte per pixel, top row first
    pixels: Vec<u8>,
}

impl Screen {
    pub fn new(width: usize, height: usize) -> Self {
        Screen {
            width,
            height,
            pixels: vec![0; width * height],
        }
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    /// `row` counts from the bottom, as the firmware's bitmap does.
    fn set(&mut self, x: i32, row: i32, on: bool) {
        if x < 0 || row < 0 || x as usize >= self.width || row as usize >= self.height {
            return;
        }
        let y = self.height - 1 - row as usize;
        self.pixels[y * self.width + x as usize] = on as u8;
    }
}

impl Stock for Screen {
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        for x in x0..=x1 {
            for row in y0..=y1 {
                self.set(x, row, color != 0);
            }
        }
    }
    /// The planes of the clipped bitmap as the firmware reads them: a column is two words, row 0 (the bottom) is bit 31 of the first; plane 1 is the write mask.
    fn blit(&mut self, clipped: &Clipped, origin_x: u32) {
        for x in 0..clipped.width() as usize {
            for row in 0..HEIGHT as usize {
                let (word, bit) = (2 * x + row / 32, 31 - row % 32);
                if clipped.plane1()[word] >> bit & 1 != 0 {
                    self.set(
                        origin_x as i32 + x as i32,
                        row as i32,
                        clipped.plane0()[word] >> bit & 1 != 0,
                    );
                }
            }
        }
    }
}
