//! Canvas clipping and the overlay mask.
use super::*;
use crate::native_page::fake_firmware::*;
use dkrt_svc_bitmap::glyph::{Blit, Shape, Stock as GlyphStock, KIND_STATIC};
use std::vec;
use std::vec::Vec;

#[test]
fn canvas_clips_and_flips_to_the_bitmap() {
    let mut clip = Clip::default();
    let mut mask = [0u32; MASK_WORDS];
    let mut c = Canvas::new(&mut clip, 99, false, &mut mask);
    c.fill_rect(10, 20, 5, 2, 1); // swapped corners
    c.fill_rect(-5, -5, 200, 100, 7); // clamps, color becomes 1
    c.fill_rect(99, 0, 120, 5, 1); // outside
    c.fill_rect(0, 53, 5, 60, 1); // outside
    c.text(-1, 0, b"x"); // 4 wide: its last column is on the canvas, the firmware cuts the rest
    c.text(-4, 0, b"x"); // wholly left of the canvas
    c.text(0, 53, b"x");
    c.text(3, 4, b"hello\0world");
    assert_eq!(clip.fills, [[5, 52 - 20, 10, 52 - 2, 1], [0, 0, 98, 52, 1]]);
    assert_eq!(
        clip.texts,
        [
            (-1, 53 - 6, b"x".to_vec()),
            (3, 53 - 4 - 6, b"hello".to_vec()) // the bottom edge of the 6-row box under the top row 4
        ]
    );
}

#[test]
fn overlay_mask_matches_the_c_header() {
    let hash = |m: &[u32]| fnv(m.iter().flat_map(|w| w.to_le_bytes()));
    let mut mask = [0u32; 99 * 2];
    for (a, b) in [(0, 22), (24, 47), (76, 98)] {
        mask_rect(&mut mask, 99, 53, a, 0, b, 19);
    }
    assert_eq!(hash(&mask), 0x459438c9);
    let visible = |x: usize, y: usize| {
        let row = 52 - y;
        (mask[x * 2 + row / 32] >> (31 - row % 32)) & 1
    };
    for x in 0..99usize {
        for y in 0..53usize {
            let want = y <= 19 && (x <= 22 || (24..=47).contains(&x) || x >= 76);
            assert_eq!(visible(x, y) == 1, want, "({x},{y})");
        }
    }
    mask_rect(&mut mask, 99, 53, -10, -10, 200, 100);
    assert_eq!(hash(&mask), 0xcc2e4403);
    for x in 0..99 {
        assert_eq!((mask[x * 2], mask[x * 2 + 1]), (u32::MAX, u32::MAX << 11));
    }
}

/// The surface the content draws on holds the planes' address once; each page starts from clean planes and an opaque mask of its own width.
#[test]
fn reset_keeps_the_planes_and_starts_each_page_clean() {
    let mut c = Clipped::empty();
    c.reset(WIDE_WIDTH);
    let at = c.plane_ptrs();
    unsafe { *at[0] = 7 };
    c.reset(99);
    assert_eq!(c.plane_ptrs(), at);
    assert_eq!((c.width(), c.plane0()[0]), (99, 0));
    assert_eq!(c.plane1()[2 * 98], u32::MAX);
    assert_eq!(
        c.plane1()[2 * 99],
        0,
        "the columns past this width are not opaque"
    );
}

/// The canvas's pixels (top-down rows) as the stock blit would leave them: a software model of `cf.draw.fn.blit` onto a bottom-up bitmap, row `k` from the bottom in bit `31 - k`.
struct Pixels {
    lit: Vec<Vec<bool>>,
}
impl Pixels {
    fn new(width: usize) -> Self {
        Pixels {
            lit: vec![vec![false; HEIGHT as usize]; width],
        }
    }
}
impl GlyphStock for Pixels {
    fn blit(&mut self, b: &Blit<'_>) {
        for (i, (col, mask)) in b.columns.iter().zip(b.mask).enumerate() {
            for bit in 0..32 {
                if mask >> bit & 1 == 0 {
                    continue;
                }
                // bit 31 is row 0 from the bottom of the one-band source
                let from_bottom = b.y + (31 - bit);
                let x = b.x + i as i32;
                if (0..HEIGHT).contains(&from_bottom) && x >= 0 && (x as usize) < self.lit.len() {
                    self.lit[x as usize][(HEIGHT - 1 - from_bottom) as usize] = col >> bit & 1 != 0;
                }
            }
        }
    }
}
impl Surface for Pixels {
    fn box_height(&mut self, _: u32) -> i32 {
        6
    }
    fn text(&mut self, _: i32, _: i32, _: &[u8]) {}
    fn text_large(&mut self, _: i32, _: i32, _: &[u8]) {}
    fn text_width(&mut self, _: u32, _: &[u8]) -> i32 {
        0
    }
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        self.each(x0, y0, x1, y1, |p| *p = color != 0);
    }
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.each(x0, y0, x1, y1, |p| *p = !*p);
    }
}
impl Pixels {
    /// `f` on every pixel of a bottom-up rectangle that is on the canvas.
    fn each(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, f: impl Fn(&mut bool)) {
        for x in x0..=x1 {
            for y in y0..=y1 {
                if (0..self.lit.len() as i32).contains(&x) && (0..HEIGHT).contains(&y) {
                    f(&mut self.lit[x as usize][(HEIGHT - 1 - y) as usize]);
                }
            }
        }
    }
}

#[test]
fn a_glyph_lands_with_its_top_left_pixel_at_the_given_place() {
    let frames = [0xe000_0000, 0xa000_0000, 0x2000_0000];
    let g = Shape::new(3, 3, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut px = Pixels::new(99);
    let mut mask = [0u32; MASK_WORDS];
    Canvas::new(&mut px, 99, false, &mut mask).glyph(&g, 0, 10, 20);
    let lit = |x: usize, y: usize| px.lit[x][y];
    // column 0 is rows 0 to 2, column 1 rows 0 and 2, column 2 row 2 (bit 31 is the top row)
    assert!(lit(10, 20) && lit(10, 21) && lit(10, 22));
    assert!(lit(11, 20) && !lit(11, 21) && lit(11, 22));
    assert!(!lit(12, 20) && !lit(12, 21) && lit(12, 22));
    let count: usize = px.lit.iter().flatten().filter(|&&b| b).count();
    assert_eq!(count, 6, "nothing else is lit");
}

#[test]
fn a_glyph_is_cut_at_every_edge_of_the_canvas() {
    let frames = [u32::MAX; 4];
    let g = Shape::new(4, 4, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let lit = |at: (i32, i32)| {
        let mut px = Pixels::new(99);
        let mut mask = [0u32; MASK_WORDS];
        Canvas::new(&mut px, 99, false, &mut mask).glyph(&g, 0, at.0, at.1);
        let mut v: Vec<(usize, usize)> = (0..99usize)
            .flat_map(|x| (0..HEIGHT as usize).map(move |y| (x, y)))
            .filter(|&(x, y)| px.lit[x][y])
            .collect();
        v.sort();
        (v.first().copied(), v.last().copied(), v.len())
    };
    assert_eq!(lit((-2, -3)), (Some((0, 0)), Some((1, 0)), 2));
    assert_eq!(lit((97, 51)), (Some((97, 51)), Some((98, 52)), 4));
    assert_eq!(lit((99, 0)).2, 0);
    assert_eq!(lit((0, 53)).2, 0);
    assert_eq!(lit((-4, 0)).2, 0);
    assert_eq!(lit((0, -4)).2, 0);
    assert_eq!(lit((0, 0)).2, 16);
}

#[test]
fn a_glyph_frame_past_the_last_draws_the_last() {
    let frames = [0x8000_0000, 0x4000_0000];
    let g = Shape::new(1, 2, KIND_STATIC, &frames, 2, &[], 0).unwrap();
    let mut px = Pixels::new(99);
    let mut mask = [0u32; MASK_WORDS];
    Canvas::new(&mut px, 99, false, &mut mask).glyph(&g, 7, 5, 5);
    assert!(px.lit[5][6] && !px.lit[5][5]);
}

/// An overlay page composites only what the page drew: a glyph marks its lit pixels, not its box.
#[test]
fn an_overlay_glyph_marks_only_its_lit_pixels() {
    let frames = [0x8000_0000, 0x0, 0x8000_0000];
    let g = Shape::new(3, 2, KIND_STATIC, &frames, 1, &[], 0).unwrap();
    let mut px = Pixels::new(99);
    let mut mask = [0u32; MASK_WORDS];
    Canvas::new(&mut px, 99, true, &mut mask).glyph(&g, 0, 4, 10);
    let marked = |x: i32, y: i32| {
        let row = HEIGHT - 1 - y;
        mask[(x * 2 + row / 32) as usize] >> (31 - row % 32) & 1 == 1
    };
    assert!(marked(4, 10) && marked(6, 10));
    assert!(!marked(5, 10) && !marked(4, 11));
}

#[test]
fn invert_frame_and_fonts_are_clipped_and_flipped_like_text_and_fill() {
    let mut clip = Clip::default();
    let mut mask = [0u32; MASK_WORDS];
    let mut c = Canvas::new(&mut clip, 99, false, &mut mask);
    c.invert_rect(10, 20, 5, 2); // swapped corners
    c.invert_rect(99, 0, 120, 5); // outside
    c.frame_rect(10, 10, 20, 14, 1);
    c.frame_rect(-5, 2, 3, 3, 1); // two rows: only the top and bottom edge
    c.text_in(3, 4, FONT_LARGE, b"AB\0C");
    c.text_in(3, 4, FONT_SMALL, b"x");
    assert_eq!(c.text_width_in(FONT_LARGE, b"AB"), 16);
    assert_eq!(
        c.text_width_in(7, b"AB"),
        8,
        "an unknown font is the small one"
    );
    assert_eq!(clip.inverts, [[5, 52 - 20, 10, 52 - 2]]);
    assert_eq!(
        clip.fills,
        [
            [10, 52 - 10, 20, 52 - 10, 1],
            [10, 52 - 14, 20, 52 - 14, 1],
            [10, 52 - 13, 10, 52 - 11, 1],
            [20, 52 - 13, 20, 52 - 11, 1],
            [0, 52 - 2, 3, 52 - 2, 1],
            [0, 52 - 3, 3, 52 - 3, 1],
        ]
    );
    assert_eq!(clip.larges, [(3, 53 - 4 - 15, b"AB".to_vec())]);
    assert_eq!(clip.texts, [(3, 53 - 4 - 6, b"x".to_vec())]);
}

/// Draws with `f` on a canvas of 99 x 53 and returns the lit pixels as a sorted list of (x, y), y counted from the top.
fn drawn(f: impl FnOnce(&mut Canvas<'_, Pixels>)) -> Vec<(usize, usize)> {
    let mut px = Pixels::new(99);
    let mut mask = [0u32; MASK_WORDS];
    f(&mut Canvas::new(&mut px, 99, false, &mut mask));
    (0..99usize)
        .flat_map(|x| (0..HEIGHT as usize).map(move |y| (x, y)))
        .filter(|&(x, y)| px.lit[x][y])
        .collect()
}

#[test]
fn fill_lands_on_the_corners_in_any_order_and_is_cut_at_all_four_edges() {
    assert_eq!(
        drawn(|c| c.fill_rect(5, 7, 6, 8, 1)),
        [(5, 7), (5, 8), (6, 7), (6, 8)]
    );
    assert_eq!(
        drawn(|c| c.fill_rect(6, 8, 5, 7, 1)).len(),
        4,
        "corners in any order"
    );
    assert_eq!(drawn(|c| c.fill_rect(-3, -3, 0, 0, 1)), [(0, 0)]);
    assert_eq!(drawn(|c| c.fill_rect(98, 52, 120, 90, 1)), [(98, 52)]);
    assert_eq!(drawn(|c| c.fill_rect(-3, 52, 0, 60, 1)), [(0, 52)]);
    assert_eq!(drawn(|c| c.fill_rect(98, -9, 110, 0, 1)), [(98, 0)]);
    assert!(drawn(|c| c.fill_rect(99, 0, 120, 5, 1)).is_empty());
    assert!(drawn(|c| c.fill_rect(0, 53, 5, 60, 1)).is_empty());
}

#[test]
fn invert_flips_what_is_there_and_is_cut_at_all_four_edges() {
    // a fill, then an inversion over part of it: the overlap goes dark, the rest of the inversion lights
    let lit = drawn(|c| {
        c.fill_rect(0, 0, 3, 0, 1);
        c.invert_rect(2, 0, 5, 0);
    });
    assert_eq!(lit, [(0, 0), (1, 0), (4, 0), (5, 0)]);
    assert_eq!(drawn(|c| c.invert_rect(-2, -2, 0, 0)), [(0, 0)]);
    assert_eq!(drawn(|c| c.invert_rect(98, 52, 105, 60)), [(98, 52)]);
    assert!(drawn(|c| c.invert_rect(99, 0, 120, 5)).is_empty());
    assert!(drawn(|c| c.invert_rect(0, 53, 5, 60)).is_empty());
}

#[test]
fn frame_draws_the_outline_only_and_each_edge_is_cut_on_its_own() {
    let lit = drawn(|c| c.frame_rect(10, 10, 14, 13, 1));
    assert_eq!(lit.len(), 14, "5 x 4 outline: 2 * 5 + 2 * 2");
    assert!(!lit.contains(&(12, 11)) && lit.contains(&(10, 11)) && lit.contains(&(14, 12)));
    assert_eq!(
        drawn(|c| c.frame_rect(14, 13, 10, 10, 1)),
        lit,
        "corners in any order"
    );
    // a frame that hangs over the left and top edges keeps its right and bottom edges where they are
    let cut = drawn(|c| c.frame_rect(-2, -2, 2, 2, 1));
    assert_eq!(cut, [(0, 2), (1, 2), (2, 0), (2, 1), (2, 2)]);
    assert_eq!(
        drawn(|c| c.frame_rect(97, 51, 120, 70, 1)).len(),
        3,
        "the top edge and the left edge"
    );
    assert!(drawn(|c| c.frame_rect(99, 0, 120, 5, 1)).is_empty());
}

#[test]
fn blit_is_cut_at_all_four_edges_and_ors_into_what_is_there() {
    let cols = [u32::MAX; 3];
    assert_eq!(drawn(|c| c.blit(&cols, 2, 4, 4)).len(), 6);
    assert_eq!(drawn(|c| c.blit(&cols, 2, -1, 0)).len(), 4, "left");
    assert_eq!(drawn(|c| c.blit(&cols, 2, 97, 0)).len(), 4, "right");
    assert_eq!(drawn(|c| c.blit(&cols, 2, 0, -1)).len(), 3, "top");
    assert_eq!(drawn(|c| c.blit(&cols, 2, 0, 52)).len(), 3, "bottom");
    assert!(
        drawn(|c| c.blit(&cols, 33, 0, 0)).is_empty(),
        "taller than a word"
    );
    // lit pixels set, dark pixels leave what is there
    let lit = drawn(|c| {
        c.fill_rect(0, 0, 2, 0, 1);
        c.blit(&[0, 0x8000_0000, 0], 1, 0, 0);
    });
    assert_eq!(lit.len(), 3);
}

#[test]
fn text_and_widths_pass_the_bounded_string_and_the_font() {
    let mut clip = Clip::default();
    let mut mask = [0u32; MASK_WORDS];
    let mut c = Canvas::new(&mut clip, 99, false, &mut mask);
    assert_eq!(
        c.text_width_in(FONT_SMALL, &[b'a'; 40]),
        32 * 4,
        "bounded to 32 bytes"
    );
    assert_eq!(
        c.text_width_in(FONT_LARGE, b"abc\0def"),
        3 * 8,
        "up to the NUL"
    );
    c.text_in(0, 52, FONT_LARGE, b"Z"); // the last row
    c.text_in(98, 0, FONT_LARGE, b"Z"); // the last column
    c.text_in(-1, 0, FONT_LARGE, b"Z"); // partly left: passed whole, the firmware cuts it
    c.text_in(-8, 0, FONT_LARGE, b"Z"); // wholly left
    c.text_in(99, 0, FONT_LARGE, b"Z");
    c.text_in(0, 53, FONT_LARGE, b"Z");
    c.text_in(0, -1, FONT_LARGE, b"Z"); // the top row is cut by the firmware
    c.text_in(0, -15, FONT_LARGE, b"Z"); // wholly above
    assert_eq!(
        clip.larges,
        [
            (0, 53 - 52 - 15, b"Z".to_vec()),
            (98, 53 - 15, b"Z".to_vec()),
            (-1, 53 - 15, b"Z".to_vec()),
            (0, 53 + 1 - 15, b"Z".to_vec())
        ]
    );
}

#[test]
fn text_y_is_the_top_row_of_the_glyph_box_in_both_fonts() {
    let mut clip = Clip::default();
    let mut mask = [0u32; MASK_WORDS];
    let mut c = Canvas::new(&mut clip, 99, false, &mut mask);
    c.text(1, 10, b"s");
    c.text_in(2, 10, FONT_SMALL, b"s");
    c.text_in(3, 10, FONT_LARGE, b"L");
    c.text(4, 0, b"top");
    c.text_in(5, 52, FONT_LARGE, b"L");
    // the surface gets the bottom edge as the firmware counts it: the box (6 rows small, 15 large) hangs below the top row
    assert_eq!(
        clip.texts,
        [
            (1, HEIGHT - 10 - 6, b"s".to_vec()),
            (2, HEIGHT - 10 - 6, b"s".to_vec()),
            (4, HEIGHT - 6, b"top".to_vec())
        ]
    );
    assert_eq!(
        clip.larges,
        [
            (3, HEIGHT - 10 - 15, b"L".to_vec()),
            (5, HEIGHT - 52 - 15, b"L".to_vec())
        ]
    );
}

#[test]
fn extreme_module_coordinates_do_not_overflow() {
    let mut clip = Clip::default();
    let mut mask = [0u32; MASK_WORDS];
    let mut c = Canvas::new(&mut clip, 99, true, &mut mask);
    let (lo, hi) = (i32::MIN, i32::MAX);
    let cols = [u32::MAX; 2];
    for (x, y) in [(lo, lo), (lo, hi), (hi, lo), (hi, hi), (lo, 0), (0, lo)] {
        c.blit(&cols, 32, x, y);
        c.frame_rect(x, y, x, y, 1);
        c.text_in(x, y, FONT_LARGE, b"A");
        c.fill_rect(x, y, x, y, 1);
    }
    c.frame_rect(lo, lo, hi, hi, 1);
    assert!(clip.texts.is_empty() && clip.larges.is_empty() && clip.blits.is_empty());
}
