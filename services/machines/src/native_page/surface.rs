use dkrt_svc_bitmap::glyph::Stock as GlyphStock;

/// The fonts of the canvas, by `dk_font`: the native font and the large ROM font.
pub const FONT_SMALL: u32 = 0;
pub const FONT_LARGE: u32 = 1;

/// The stock draw routines of the firmware over a bitmap. Rows are bottom-origin, as the firmware counts them. It is also the destination of the glyph blit (`dkrt-svc-bitmap`'s
/// `Stock`: the one blit of a glyph, which the knob cells use as well).
pub trait Surface: GlyphStock {
    /// Text at (x, y) in the native font, `text` already bounded to 32 bytes: `y` is the row of the bottom edge of its glyph box, as the firmware's text routines take it.
    fn text(&mut self, x: i32, y: i32, text: &[u8]);
    /// The same in the large ROM font (the native font where the firmware has none), `y` likewise the bottom edge of the box.
    fn text_large(&mut self, x: i32, y: i32, text: &[u8]);
    /// The rows of the glyph box of `font` (`FONT_SMALL` or `FONT_LARGE`); the canvas turns the top row a module gives into the bottom edge with it. A firmware that does not have the large font
    /// draws the native one, so it answers the native height for it.
    fn box_height(&mut self, font: u32) -> i32;
    /// The width in pixels of `text` in `font` (`FONT_SMALL` or `FONT_LARGE`).
    fn text_width(&mut self, font: u32, text: &[u8]) -> i32;
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32);
    /// Inverts the pixels of the rectangle.
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32);
}

/// The firmware canvas the clipped bitmap is composited onto.
pub trait Stock {
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32);
    /// Blits the clipped bitmap with its plane 1 as write mask at `origin_x`.
    fn blit(&mut self, clipped: &super::canvas::Clipped, origin_x: u32);
}
