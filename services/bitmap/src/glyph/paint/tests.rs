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
    // the stock knob is 17 rows with its bottom row at the passed y: the glyph's box is that box (top and bottom)
    // the stock knob lights x' + 1 .. x' + 17 (finding 203 section 7): a glyph of its width starts at x' + 1
    assert_eq!((*x, *y), (24 + 1, 7));
}

#[test]
fn a_shorter_glyph_is_centred_in_the_knob_box() {
    let frames = [0u32; 9];
    let g = Shape::new(9, 9, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1, 0, &mut s, 24, 7);
    assert_eq!(s.blits[0].4, 7 + 4);
}

#[test]
fn a_thirty_two_row_glyph_writes_every_row() {
    let frames = [0u32; 4];
    let g = Shape::new(4, 32, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut s = FakeStock::default();
    draw(&g, 0, 1, 0, &mut s, 0, 0);
    assert_eq!(s.blits[0].1, [u32::MAX; 4]);
}

#[test]
fn a_glyph_is_centred_in_the_stock_knob_box_whatever_its_width() {
    // the box is x' + 1 .. x' + 17, its centre x' + 9. Every width from 1 to 25 (the 18 and the 25 of the stock picture and an overflow among them) leaves the same room at the
    // left and at the right of the box, the spare column on the right (a glyph wider than the box starts left of it, as far left as it reaches right)
    for width in 1..=25 {
        let (column, _) = glyph_origin(24, 7, width, 17);
        let (left, right) = (column - (24 + 1), (24 + 17) - (column + width - 1));
        assert!(
            left == right || left + 1 == right,
            "width {width}: {left} / {right}"
        );
    }
    // the columns the stock paint gives (finding 189, main's cases from #1271)
    for (width, column) in [(1, 9), (9, 5), (17, 1), (18, 0), (19, 0), (25, -3)] {
        assert_eq!(
            glyph_origin(24, 7, width, 17).0,
            24 + column,
            "width {width}"
        );
    }
}

#[test]
fn a_glyph_is_centred_down_the_stock_knob_box() {
    for (height, row) in [(1, 8), (8, 4), (9, 4), (17, 0), (18, -1)] {
        assert_eq!(glyph_origin(24, 7, 9, height).1, 7 + row, "height {height}");
    }
}
