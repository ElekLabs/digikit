/* <dk/ui/widgets/zoom.h>: a zoom readout (the ZOOM cell): the zoom icon (`play/zoom`, 9x9) and the ratio as "xN" in the small font, the pair placed in the box it is given by
   `place` (centred by default); the text is centred on the icon's rows. `ratio` is a Q8 number (256 is x1). One decimal below 10 ("x1.4"), none from 10 ("x512"), "xMAX" above
   9999. The text is at most 5 characters. The background is not cleared. */
#ifndef DK_UI_WIDGETS_ZOOM_H
#define DK_UI_WIDGETS_ZOOM_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/metrics/zoom.h>

/** The measurements inside a zoom cell. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_zoom_style {
    int32_t gap; /**< between the icon and the text */
} dk_zoom_style;

/**
 * The stock style, from <dk/ui/metrics/zoom.h>.
 * @return the stock measurements
 */
static inline dk_zoom_style dk_zoom_style_stock(void)
{
    dk_zoom_style s = {DK_ZOOM_GAP};
    return s;
}

/**
 * Writes the text of `ratio` (Q8) into `out`.
 * @param out 6 bytes
 * @param ratio the zoom ratio in Q8 (256 is x1)
 */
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

/**
 * Draws the zoom icon and ratio placed in `box`.
 * @param box the box to draw in
 * @param place where the pair sits in the box
 * @param icon the zoom icon (`&dk_glyph_play_zoom`); NULL draws nothing
 * @param ratio the zoom ratio in Q8
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_zoom_draw(const dk_canvas *box, dk_place place, const dk_glyph *icon,
                                uint32_t ratio, const dk_zoom_style *style)
{
    dk_zoom_style stock;
    dk_sub_canvas at;
    char text[6];
    if (!box || !box->glyph || !box->text || !box->text_width || !icon)
        return;
    if (!style) {
        stock = dk_zoom_style_stock();
        style = &stock;
    }
    dk_zoom_text(text, ratio);
    at = dk_layout_place_at(box, (int32_t)icon->w + style->gap + box->text_width(box, text),
                            (int32_t)icon->h, place);
    box->glyph(box, icon, 0, at.x, at.y);
    box->text(box, at.x + (int32_t)icon->w + style->gap, at.y + ((int32_t)icon->h - 6) / 2, text);
}
#endif
