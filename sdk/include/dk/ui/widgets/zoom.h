/**
 * @file dk/ui/widgets/zoom.h
 * The zoom widget shows a zoom ratio: an icon and a text such as "x1.4" or "x512".
 *
 * Use it on a screen with a zoom control. Give `dk_zoom_draw` the box, the zoom icon and the ratio. The text shows one decimal below 10, and "xMAX" above 9999. It does not clear the box.
 */
#ifndef DK_UI_WIDGETS_ZOOM_H
#define DK_UI_WIDGETS_ZOOM_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/metrics/zoom.h>

/** The measurements of the zoom widget. Get the stock values with `dk_zoom_style_stock`, change the fields that you need, and give the struct to `dk_zoom_draw`. */
typedef struct dk_zoom_style {
    int32_t gap; /**< the pixels between the icon and the text */
} dk_zoom_style;

/**
 * Returns the style of the stock zoom widget.
 * @return the style
 */
static inline dk_zoom_style dk_zoom_style_stock(void)
{
    dk_zoom_style s = {DK_ZOOM_GAP};
    return s;
}

/**
 * Writes the text of a zoom ratio.
 * @param out room for 6 bytes
 * @param ratio the ratio times 256: 256 is x1
 */
static inline void dk_zoom_text(char out[6], uint32_t ratio)
{
    uint32_t tenths;
    uint32_t value;
    uint32_t n;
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
    n = value >= 1000 ? 4 : value >= 100 ? 3 : value >= 10 ? 2 : 1;
    out[n + 1] = 0;
    for (uint32_t k = n; k; k--) {
        out[k] = (char)('0' + value % 10);
        value /= 10;
    }
}

/**
 * Draws the zoom icon and the ratio, in the box `box`.
 * @param box the box to draw in; NULL or a canvas without a `glyph`, `text` or `text_width` call draws nothing
 * @param place where the icon and text stand in the box
 * @param icon the zoom icon, `&dk_glyph_play_zoom`; NULL draws nothing
 * @param ratio the ratio times 256: 256 is x1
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
