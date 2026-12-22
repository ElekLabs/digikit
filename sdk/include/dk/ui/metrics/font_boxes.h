/* <dk/ui/metrics/font_boxes.h>: where the text of each stock font sits on a text row (finding 203 section 1 [V]). The firmware's text y is the BASELINE (y-up): a glyph spans from
   `descent` rows under the baseline to `ascent` rows from it, capitals start on the baseline, and the topmost glyph row on the screen is the baseline's screen row less ascent - 1. In
   a box that starts at the glyph's top row (the `text` of `dk_canvas`), capitals therefore begin one row down for the UI font (its tallest row is for ascenders), at the top for the narrow font.
   - UI font (DK_FONT_SMALL_HEIGHT rows high, DK_FONT_SMALL_BEARING): ascent 5, descent 1; capitals 5 rows. The one `font_metrics.h` holds the widths of.
   - narrow font (5 rows, bearing 0): ascent 5, descent 0. The font data comes later; its place is here.
   - large font (DK_FONT_LARGE_HEIGHT rows, DK_FONT_LARGE_BEARING): ascent 13, descent 2. */
#ifndef DK_UI_METRICS_FONT_BOXES_H
#define DK_UI_METRICS_FONT_BOXES_H

enum {
    DK_FONT_UI_ASCENT = 5,
    DK_FONT_UI_DESCENT = 1,
    DK_FONT_NARROW_ASCENT = 5,
    DK_FONT_NARROW_DESCENT = 0,
    DK_FONT_LARGE_ASCENT = 13,
    DK_FONT_LARGE_DESCENT = 2
};

#endif
