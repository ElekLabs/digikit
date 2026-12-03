/* knob_glyph.h: the stock encoder glyph (17 x 17) drawn by the module at any value (src/knob_glyph.c), for a knob whose indicator is not its raw value. */
#ifndef XFADE_KNOB_GLYPH_H
#define XFADE_KNOB_GLYPH_H
#include <dk/page/page.h>

/* Clears the 17 x 17 tile at (x, y) and draws the stock encoder glyph at `value` (0 .. 127) in it. */
void xfade_knob_glyph(const dk_page_canvas_v1 *c, int x, int y, unsigned value);
#endif
