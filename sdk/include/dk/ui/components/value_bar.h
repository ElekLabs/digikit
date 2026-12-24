/* <dk/ui/components/value_bar.h>: a horizontal bar for a value 0..`max`. It fills the box it is given: a one-pixel frame round the whole box, the inside filled from the left in
   proportion (the inside is `width - 2 * inset` pixels: 0 shows none, `max` fills it). A value above `max` counts as `max`; `max` of 0 draws the empty frame; a box with no inside draws
   nothing. A box of DK_VALUE_BAR_HEIGHT rows (<dk/ui/metrics/value_bar.h>) gives the stock bar. */
#ifndef DK_UI_COMPONENTS_VALUE_BAR_H
#define DK_UI_COMPONENTS_VALUE_BAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/value_bar.h>

/** The measurements inside a value bar. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_value_bar_style {
    int32_t inset; /**< the frame: the fill starts this far inside the box; at least 1 */
} dk_value_bar_style;

/**
 * The stock style, from <dk/ui/metrics/value_bar.h>.
 * @return the stock measurements
 */
static inline dk_value_bar_style dk_value_bar_style_stock(void)
{
    dk_value_bar_style s = {DK_VALUE_BAR_INSET};
    return s;
}

/**
 * Draws the value bar in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param value the value; above `max` it counts as `max`
 * @param max the value of a full bar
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
