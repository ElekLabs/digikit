//! Drawing one parameter glyph: the frame the value picks, blitted into the cell where the stock knob would be.
use super::shape::{Shape, MAX_WIDTH};

/// The columns of the stock knob cell's picture, from the `x` the cell paint passes: the painters of every template code a module parameter copies draw a picture
/// centred on column `x + 9` (DT2 1.17, DN2 1.12 and Syntakt 1.42, read from the images, docs/findings/189 "Where the stock picture sits": 19-column frames blitted at `x`,
/// 17-column frames at `x + 1`, 21-column frames at `x - 1`). A glyph is centred on that column, not on the 26-column cell pitch: blitted at `x + (26 - w) / 2`, an
/// odd-width glyph's centre was on `x + 12`, 3 columns right of the stock picture. An odd width is centred exactly, an even one half a column to the left, and a
/// glyph wider than 19 columns reaches as far left as right.
pub const PICTURE_W: i32 = 19;
/// The rows of the stock knob picture: 17, whose bottom row is at the `y` the cell paint passes (the bitmap is bottom-origin). A glyph is centred in these rows, not in
/// the 27-row cell: a taller box would sit 5 rows too high, cover the label of the row above and, in the first row, run under the title bar.
pub const KNOB_H: i32 = 17;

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

/// Draw the glyph `shape` for the value `raw` of a parameter of the range `min..=max`, centred in the box of the cell whose knob graphic would be at `(x, y)`.
pub fn draw(
    shape: &Shape<'_>,
    min: i32,
    max: i32,
    raw: i32,
    stock: &mut impl Stock,
    x: i32,
    y: i32,
) {
    blit_rows(
        stock,
        shape.columns(shape.frame(raw, min, max)),
        shape.height(),
        0..shape.height(),
        Cover::Box,
        x + (PICTURE_W - shape.width() as i32).div_euclid(2),
        y + (KNOB_H - shape.height() as i32) / 2,
    );
}

#[cfg(test)]
mod tests;
