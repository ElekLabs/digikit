//! Fakes shared by the host tests of the native page: the firmware view, the clip surface, the stock canvas and a content module that records what it is given.
use super::*;
use dkrt_test_support::FakeCore;
use std::boxed::Box;
use std::cell::RefCell;
use std::vec::Vec;

pub fn fnv(bytes: impl IntoIterator<Item = u8>) -> u32 {
    bytes
        .into_iter()
        .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

pub struct FakeView {
    pub index: u32,
    pub ty: i32,
    pub track: u32,
    values: [(u32, i32); 16],
    pub invalidated: RefCell<u32>,
}
impl FakeView {
    pub fn new() -> Self {
        FakeView {
            index: 1,
            ty: 3,
            track: 0,
            values: [(0, 0); 16],
            invalidated: RefCell::new(0),
        }
    }
    pub fn set(mut self, code: u32, v: i32) -> Self {
        let slot = self
            .values
            .iter_mut()
            .find(|s| s.0 == 0 || s.0 == code)
            .unwrap();
        *slot = (code, v);
        self
    }
}
impl View for FakeView {
    fn page_index(&self) -> u32 {
        self.index
    }
    fn page_count(&self) -> u32 {
        2
    }
    fn native_type(&self) -> i32 {
        self.ty
    }
    fn track(&self) -> u32 {
        self.track
    }
    fn value(&self, code: u32) -> i32 {
        self.values.iter().find(|s| s.0 == code).map_or(0, |s| s.1)
    }
    fn invalidate(&self) {
        *self.invalidated.borrow_mut() += 1;
    }
}

#[derive(Default)]
pub struct Clip {
    pub fills: Vec<[i32; 5]>,
    pub texts: Vec<(i32, i32, Vec<u8>)>,
    pub larges: Vec<(i32, i32, Vec<u8>)>,
    pub inverts: Vec<[i32; 4]>,
    pub blits: Vec<(Vec<u32>, Vec<u32>, u32, i32, i32)>,
}
impl dkrt_svc_bitmap::glyph::Stock for Clip {
    fn blit(&mut self, b: &dkrt_svc_bitmap::glyph::Blit<'_>) {
        self.blits
            .push((b.columns.to_vec(), b.mask.to_vec(), b.height, b.x, b.y));
    }
}
impl Surface for Clip {
    fn box_height(&mut self, font: u32) -> i32 {
        if font == FONT_LARGE {
            15
        } else {
            6
        }
    }
    fn text_large(&mut self, x: i32, y: i32, text: &[u8]) {
        self.larges.push((x, y, text.to_vec()));
    }
    fn text_width(&mut self, font: u32, text: &[u8]) -> i32 {
        text.len() as i32 * if font == FONT_LARGE { 8 } else { 4 }
    }
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.inverts.push([x0, y0, x1, y1]);
    }
    fn text(&mut self, x: i32, y: i32, text: &[u8]) {
        self.texts.push((x, y, text.to_vec()));
    }
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: i32) {
        self.fills.push([x0, y0, x1, y1, c]);
    }
}
#[derive(Default)]
pub struct Firmware {
    pub fills: Vec<[i32; 5]>,
    pub blits: Vec<(u32, u32, Vec<u32>)>,
}
impl Stock for Firmware {
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: i32) {
        self.fills.push([x0, y0, x1, y1, c]);
    }
    fn blit(&mut self, clipped: &Clipped, origin_x: u32) {
        self.blits
            .push((origin_x, clipped.width(), clipped.plane1().to_vec()));
    }
}

/// A module whose draw callback records the state it got and then draws.
#[derive(Default)]
pub struct Module {
    pub states: Vec<State>,
    pub events: Vec<(u32, u32, i32, bool)>, // (state track, control, delta, coarse)
    pub flags: Vec<u32>,                    // the flags word of each event
    pub rects: Vec<[i32; 5]>,
    pub gone: bool, // the module is unloaded: nothing runs
}
impl Content<Clip> for Module {
    fn draw(&mut self, _p: &NativePage, s: &State, canvas: &mut Canvas<'_, Clip>) -> bool {
        if self.gone {
            return false;
        }
        self.states.push(s.clone());
        for r in &self.rects {
            canvas.fill_rect(r[0], r[1], r[2], r[3], r[4]);
        }
        true
    }
    fn input(&mut self, _p: &NativePage, s: &State, e: &InputEvent) -> bool {
        if self.gone {
            return false;
        }
        let b = e.to_bytes();
        let word = |i: usize| u32::from_be_bytes(b[4 * i..4 * i + 4].try_into().unwrap());
        self.events
            .push((s.track(), word(1), word(3) as i32, word(4) != 0));
        self.flags.push(word(2));
        true
    }
}

/// Page of type 3, index 1, in a table that has device addresses in `core`: PARAM code 40 on encoder H (position 7), LOCAL control 9 on encoder A.
pub fn table(core: &FakeCore, flags: u32, index: u32) -> Box<PageTable> {
    let mut t = Box::new(PageTable::new(0));
    core.place(&mut *t);
    let mut b = [[0u32; 3]; 8];
    b[0] = [2, 9, 0];
    b[1] = [1, 40, 7];
    t.register(
        3,
        index,
        2,
        flags,
        b"Title",
        0x1000,
        0x2000,
        &b,
        &[41, 42],
        0,
        false,
        Default::default(),
    )
    .unwrap();
    t
}
