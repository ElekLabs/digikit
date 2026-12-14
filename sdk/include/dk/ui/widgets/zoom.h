/* <dk/ui/widgets/zoom.h>: a zoom readout (the ZOOM cell): the zoom icon (`play/zoom`, 9x9) and the ratio as "xN" in the small font, centred horizontally on column `x` (the pair icon + text is centred, so `x` is its middle, not its left edge), icon top `y`; the text is
   centred on the icon's rows. `ratio` is a Q8 number (256 is x1). One decimal below 10 ("x1.4"), none from 10 ("x512"), "xMAX" above 9999. The text is at most 5
   characters. The background is not cleared. */
#ifndef DK_UI_WIDGETS_ZOOM_H
#define DK_UI_WIDGETS_ZOOM_H
#include <dk/platform/canvas.h>

/* Writes the text of `ratio` (Q8) into `out` (6 bytes). */
static inline void dk_zoom_text(char out[6], uint32_t ratio)
{
    uint32_t tenths;
    uint32_t value;
    char digits[6];
    uint32_t k = 0, at = 1;
    out[0] = 'x';
    tenths = (uint32_t)(((uint64_t)ratio * 10u + 128u) / 256u);
    if (tenths < 100) {
        out[1] = (char)('0' + tenths / 10);
        out[2] = '.';
        out[3] = (char)('0' + tenths % 10);
        out[4] = 0;
        return;
    }
    value = (uint32_t)(((uint64_t)ratio + 128u) / 256u);
    if (value > 9999) {
        out[1] = 'M';
        out[2] = 'A';
        out[3] = 'X';
        out[4] = 0;
        return;
    }
    do {
        digits[k++] = (char)('0' + value % 10);
        value /= 10;
    } while (value);
    while (k)
        out[at++] = digits[--k];
    out[at] = 0;
}

static inline void dk_zoom_draw(const dk_canvas *c, const dk_glyph *icon, int32_t x, int32_t y,
                                uint32_t ratio)
{
    char text[6];
    int32_t left;
    if (!c || !c->glyph || !c->text || !c->text_width || !icon)
        return;
    dk_zoom_text(text, ratio);
    left = x - ((int32_t)icon->w + 1 + c->text_width(c, text)) / 2;
    c->glyph(c, icon, 0, left, y);
    c->text(c, left + (int32_t)icon->w + 1, y + ((int32_t)icon->h - 6) / 2, text);
}
#endif
