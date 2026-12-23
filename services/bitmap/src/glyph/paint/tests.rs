use super::*;
use crate::glyph::{KIND_STATIC, KIND_VALUE};
use std::vec::Vec;

/// One blit: columns, mask, height, x, y.
type Recorded = (Vec<u32>, Vec<u32>, u32, i32, i32);

#[derive(Default)]
struct FakeStock {
    blits: Vec<Recorded>,
}
impl Stock for FakeStock {
    fn blit(&mut self, b: &Blit<'_>) {
        self.blits
            .push((b.columns.to_vec(), b.mask.to_vec(), b.height, b.x, b.y));
    }
}

#[test]
fn the_frame_a_value_picks_is_blitted_with_its_columns_and_a_mask_of_its_rows() {
    // 3 columns, 10 rows, two frames
    let frames = [
        0x8000_0000,
        0xc000_0000,
        0xe000_0000,
        0x0040_0000,
        0x0080_0000,
        0x00c0_0000,
    ];
    let map = [0u16, 1];
    let g = Shape::new(3, 10, KIND_VALUE, &frames, 2, &map, 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1000, 1000, &mut s, 24, 7);
    let (cols, mask, h, _, _) = &s.blits[0];
    // the bitmap is bottom-origin: the ten rows are reversed within the top ten bits (a glyph's top row is data bit 31, and the bitmap's bit 22)
    assert_eq!(cols, &[0x8000_0000, 0x4000_0000, 0xc000_0000]);
    assert_eq!(*h, 10);
    // the top ten bits of each column are written: bits 31 down to 22
    assert_eq!(mask, &[0xffc0_0000; 3]);
    s.blits.clear();
    draw(&g, 0, 1000, 0, &mut s, 24, 7);
    assert_eq!(s.blits[0].0, [0x0040_0000, 0x00c0_0000, 0x01c0_0000]);
}

#[test]
fn a_glyph_of_the_knob_height_sits_exactly_in_the_stock_knob_box() {
    let frames = [0u32; 17];
    let g = Shape::new(17, 17, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1, 0, &mut s, 24, 7);
    let (_, mask, _, x, y) = &s.blits[0];
    assert_eq!(mask.len(), 17);
    // the stock knob is 17 rows with its bottom row at the passed y, centred on column x + 9: the glyph covers 25..41, as a 17-column stock frame blitted at x + 1
    assert_eq!((*x, *y), (25, 7));
}

#[test]
fn a_wider_glyph_reaches_left_as_far_as_right() {
    let frames = [0u32; 25];
    let g = Shape::new(25, 17, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1, 0, &mut s, 102, 7);
    // centred on x + 9 = 111: the 25 columns 99..123
    assert_eq!(s.blits[0].3, 99);
}

#[test]
fn an_even_width_glyph_leans_half_a_column_left() {
    let frames = [0u32; 18];
    let g = Shape::new(18, 17, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1, 0, &mut s, 24, 7);
    // centre 33: the 18 columns 24..41
    assert_eq!(s.blits[0].3, 24);
}

#[test]
fn a_shorter_glyph_is_centred_in_the_knob_box() {
    let frames = [0u32; 9];
    let g = Shape::new(9, 9, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1, 0, &mut s, 24, 7);
    assert_eq!(s.blits[0].4, 7 + (KNOB_H - 9) / 2);
}

#[test]
fn a_thirty_two_row_glyph_writes_every_row() {
    let frames = [0u32; 4];
    let g = Shape::new(4, 32, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1, 0, &mut s, 0, 0);
    assert_eq!(s.blits[0].1, [u32::MAX; 4]);
}
