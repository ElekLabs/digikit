/**
 * @file dk/ui/components/value_bar.h
 * A value bar is a horizontal bar in a frame that shows a value from 0 to a maximum.
 *
 * Use it to show a level or a progress. Give `dk_value_bar_draw` the box, the value and the maximum. A box of `DK_VALUE_BAR_HEIGHT` rows gives the usual bar.
 */
#ifndef DK_UI_COMPONENTS_VALUE_BAR_H
#define DK_UI_COMPONENTS_VALUE_BAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/value_bar.h>

/** The measurements of a value bar. Get the stock values with `dk_value_bar_style_stock`, change the fields that you need, and give the struct to `dk_value_bar_draw`. */
typedef struct dk_value_bar_style {
    int32_t
        inset; /**< the distance from the edge of the box to the fill; a value below 1 counts as 1 */
} dk_value_bar_style;

/**
 * Returns the style of the usual value bar.
 * @return the style
 */
static inline dk_value_bar_style dk_value_bar_style_stock(void)
{
    dk_value_bar_style s = {DK_VALUE_BAR_INSET};
    return s;
}

/**
 * Draws the value bar in the box `c`: the frame, then the fill from the left.
 * @param c the box; the call draws nothing when `c` is NULL, has no `fill_rect` or `frame_rect` call, or is too small for a fill
 * @param value the value; a value above `max` counts as `max`
 * @param max the value of a full bar; 0 draws the frame only
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_value_bar_draw(const dk_canvas *c, uint32_t value, uint32_t max,
                                     const dk_value_bar_style *style)
{
    dk_value_bar_style stock;
    int32_t w, h, in;
    uint32_t inner, fill;
    if (!c || !c->fill_rect || !c->frame_rect)
        return;
    if (!style) {
        stock = dk_value_bar_style_stock();
        style = &stock;
    }
    in = style->inset < 1 ? 1 : style->inset;
    w = (int32_t)c->width;
    h = (int32_t)c->height;
    if (w < 2 * in + 1 || h < 2 * in + 1)
        return;
    c->fill_rect(c, 0, 0, w - 1, h - 1, 0);
    c->frame_rect(c, 0, 0, w - 1, h - 1, 1);
    inner = (uint32_t)(w - 2 * in);
    if (value > max)
        value = max;
    fill = max ? (uint32_t)(((uint64_t)value * inner + max / 2) / max) : 0;
    if (fill)
        c->fill_rect(c, in, in, in + (int32_t)fill - 1, h - 1 - in, 1);
}
#endif
