//! Drawing one parameter glyph: the frame the value picks, blitted into the cell where the stock knob would be.
use super::shape::{Shape, MAX_WIDTH};
use dkrt_sdk::knob_box::{KNOB_BOX_H, KNOB_BOX_W, KNOB_BOX_X, KNOB_ORIGIN_X};

/// The top-left of a glyph of `width` x `height` pixels, from `origin_x` and `origin_y`: the stock cell origin x' that the cell paint passes (3 columns right of the left edge of the C cell's box,
/// `KNOB_ORIGIN_X`) and the row of the knob box's bottom edge (the bitmap is bottom-origin). The glyph is centred in the stock knob box (docs/findings/189 and 203; `[knob_box]` of sdk/decl): 17 x 17,
/// from x' + 1. A taller box would sit 5 rows too high, cover the label of the row above and, in the first row, run under the title bar.
/// The one rule of the glyph's place: `param_row.c` centres in the same box with `dk_layout_place`. A spare column goes to the right (the glyph starts as far left as the integer halving gives). A spare row
/// is a difference of the two bitmaps (the C canvas counts from the top, this one from the bottom), and it only shows for an even height: every glyph the digikit set puts in a knob cell is 17 or 9 rows
/// (`mise run glyphs:json`: the other heights are the brand, font and LED glyphs, which no cell draws), so the question of which side stock leaves it on does not arise.
pub fn glyph_origin(origin_x: i32, origin_y: i32, width: i32, height: i32) -> (i32, i32) {
    (
        origin_x + KNOB_BOX_X - KNOB_ORIGIN_X + (KNOB_BOX_W - width).div_euclid(2),
        origin_y + (KNOB_BOX_H - height).div_euclid(2),
    )
}

/// One blit of a glyph frame in the stock bitmap's own order: the bitmap is bottom-origin (as `native_page/canvas.rs` draws into it), so `columns` hold the frame's rows
/// upside down in the top `height` bits of each word (row `r` from the top of the glyph is bit `32 - height + r`), `mask` the words that say which pixels are written (the same
/// top `height` bits), `(x, y)` where the frame goes in the stock bitmap's coordinates.
pub struct Blit<'a> {
    pub columns: &'a [u32],
    pub mask: &'a [u32],
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

/// The stock bitmap's blit (`cf.draw.fn.blit`) as the service reaches it: the file implements it over the firmware, a test over a fake.
pub trait Stock {
    fn blit(&mut self, blit: &Blit<'_>);
}

/// What a blit writes of the rectangle it covers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cover {
    /// Every pixel of the box: the glyph replaces what is there (a knob cell).
    Box,
    /// The lit pixels only: the glyph is ORed into what is there (a canvas).
    Lit,
}

/// Blit the glyph `rows` (top-down, within `0..height`) of `columns` (bit 31 is the top row of the glyph) with the bottom row of the whole `height` box at row `y` of the stock
/// bitmap, which counts rows from the bottom; only `rows` are written (a caller cuts a glyph at an edge by passing fewer rows). The one place that turns a glyph's rows upside down for the stock bitmap, for the knob cell and for the page canvas.
pub fn blit_rows(
    stock: &mut impl Stock,
    columns: &[u32],
    height: u32,
    rows: core::ops::Range<u32>,
    cover: Cover,
    x: i32,
    y: i32,
) {
    if rows.is_empty() || rows.end > height || height > 32 {
        return;
    }
    // glyph row r is bit r + 32 - height of a turned word
    let n = rows.end - rows.start;
    let keep = (u32::MAX >> (32 - n)) << (32 - height + rows.start);
    for (c0, chunk) in columns.chunks(MAX_WIDTH).enumerate() {
        let mut pixels = [0u32; MAX_WIDTH];
        let mut mask = [0u32; MAX_WIDTH];
        for (i, word) in chunk.iter().enumerate() {
            pixels[i] = (word.reverse_bits() << (32 - height)) & keep;
            mask[i] = match cover {
                Cover::Box => keep,
                Cover::Lit => pixels[i],
            };
        }
        stock.blit(&Blit {
            columns: &pixels[..chunk.len()],
            mask: &mask[..chunk.len()],
            height,
            x: x + (c0 * MAX_WIDTH) as i32,
            y,
        });
    }
}

/// Draw the glyph `shape` for the value `raw` of a parameter of the range `min..=max`, centred in the stock knob box of the cell whose origin is `(x, y)`.
pub fn draw(
    shape: &Shape<'_>,
    min: i32,
    max: i32,
    raw: i32,
    stock: &mut impl Stock,
    x: i32,
    y: i32,
) {
    let (gx, gy) = glyph_origin(x, y, shape.width() as i32, shape.height() as i32);
    blit_rows(
        stock,
        shape.columns(shape.frame(raw, min, max)),
        shape.height(),
        0..shape.height(),
        Cover::Box,
        gx,
        gy,
    );
}

#[cfg(test)]
mod tests;
