//! The fake of the firmware's drawing calls that keeps the pixels, for the canvas contract (canvas.contract.test.txt): compiled by path into the conformance test of each Rust `dk_canvas`
//! provider (the machine page's `services/machines/src/native_page/canvas/conformance.rs` and the stories host's `packages/dkstories/src/canvas_c/conformance.rs`), which bring `Surface`,
//! `GlyphStock`, `Blit`, `FONT_LARGE`, `invert_pixels`, `HEIGHT` and `WIDTH` into scope. Test code only.
use super::{invert_pixels, Blit, GlyphStock, Surface, FONT_LARGE, HEIGHT, WIDTH};
use std::vec;
use std::vec::Vec;

/// The firmware side, rows counted from the bottom as it counts them; the fake font and its cutting are those of the cases file.
pub struct Pixels {
    pub lit: Vec<Vec<bool>>, // [x][row from the top]
}
impl Pixels {
    pub fn new() -> Self {
        Pixels {
            lit: vec![vec![false; HEIGHT as usize]; WIDTH],
        }
    }
    fn set(&mut self, x: i32, from_bottom: i32, v: bool) {
        if (0..WIDTH as i32).contains(&x) && (0..HEIGHT).contains(&from_bottom) {
            self.lit[x as usize][(HEIGHT - 1 - from_bottom) as usize] = v;
        }
    }
    fn text_of(&mut self, x: i32, y: i32, text: &[u8], (h, boxw, adv): (i32, i32, i32)) {
        for i in 0..text.len() as i32 {
            let at = x + adv * i;
            if at < 0 || at + boxw > WIDTH as i32 {
                continue;
            }
            for r in 0..h {
                for c in 0..boxw {
                    self.set(at + c, y + r, true);
                }
            }
        }
    }
    fn each(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, f: impl Fn(bool) -> bool) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                if (0..WIDTH as i32).contains(&x) && (0..HEIGHT).contains(&y) {
                    let p = &mut self.lit[x as usize][(HEIGHT - 1 - y) as usize];
                    *p = f(*p);
                }
            }
        }
    }
}
impl GlyphStock for Pixels {
    fn blit(&mut self, b: &Blit<'_>) {
        for (i, (col, mask)) in b.columns.iter().zip(b.mask).enumerate() {
            for k in 0..32 {
                if mask >> (31 - k) & 1 != 0 {
                    self.set(b.x + i as i32, b.y + k, col >> (31 - k) & 1 != 0);
                }
            }
        }
    }
}
impl Surface for Pixels {
    fn text(&mut self, x: i32, y: i32, text: &[u8]) {
        self.text_of(x, y, text, (6, 4, 5));
    }
    fn text_large(&mut self, x: i32, y: i32, text: &[u8]) {
        self.text_of(x, y, text, (15, 7, 8));
    }
    fn box_height(&mut self, font: u32) -> i32 {
        if font == FONT_LARGE {
            15
        } else {
            6
        }
    }
    fn text_width(&mut self, font: u32, text: &[u8]) -> i32 {
        text.len() as i32 * if font == FONT_LARGE { 8 } else { 5 }
    }
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        self.each(x0, y0, x1, y1, |_| color != 0);
    }
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        invert_pixels(x0, y0, x1, y1, |x, y| self.each(x, y, x, y, |p| !p));
    }
}
