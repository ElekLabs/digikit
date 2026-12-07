//! Drawing one parameter glyph: the frame the value picks, blitted into the cell where the stock knob would be.
use super::shape::{Shape, MAX_WIDTH};

/// The knob cell the stock sprite fills: a glyph is centred in it.
pub const CELL_W: i32 = 26;
pub const CELL_H: i32 = 27;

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

/// Draw the glyph `shape` for the value `raw` of a parameter of the range `min..=max`, centred in the cell whose knob graphic would be at `(x, y)`.
pub fn draw(
    shape: &Shape<'_>,
    min: i32,
    max: i32,
    raw: i32,
    stock: &mut impl Stock,
    x: i32,
    y: i32,
) {
    let frame = shape.columns(shape.frame(raw, min, max));
    // the glyph data has its top row at bit 31; the bitmap's rows run bottom up from bit 31, so the rows are reversed within the top `height` bits
    let rows = u32::MAX << (32 - shape.height());
    let mut columns = [0u32; MAX_WIDTH];
    let mut mask = [0u32; MAX_WIDTH];
    for (i, word) in frame.iter().enumerate() {
        columns[i] = word.reverse_bits() << (32 - shape.height());
        mask[i] = rows;
    }
    stock.blit(&Blit {
        columns: &columns[..frame.len()],
        mask: &mask[..frame.len()],
        height: shape.height(),
        x: x + (CELL_W - shape.width() as i32) / 2,
        y: y + (CELL_H - shape.height() as i32) / 2,
    });
}

#[cfg(test)]
mod tests;
