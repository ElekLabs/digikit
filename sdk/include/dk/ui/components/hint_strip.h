/* <dk/ui/components/hint_strip.h>: the strip at the bottom of a screen. It fills the box it is given: a dotted rule on the box's top row and one line of `text` in the small font,
   centred across the box, `style->height` rows in all (<dk/ui/metrics/strips.h>). Text wider than the box starts at its left edge and is cut at the right. The box is the hint
   strip of `dk_layout_strips` (<dk/ui/layout/strips.h>). */
#ifndef DK_UI_COMPONENTS_HINT_STRIP_H
#define DK_UI_COMPONENTS_HINT_STRIP_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/strips.h>

/** The measurements inside a hint strip. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_hint_strip_style {
    int32_t height;    /**< rows of the strip, from the top of the box; cleared before drawing */
    int32_t text_y;    /**< the text's top row */
    int32_t rule_step; /**< columns between the dots of the rule; at least 1 */
} dk_hint_strip_style;

/**
 * The stock style, from <dk/ui/metrics/strips.h>.
 * @return the stock measurements
 */
static inline dk_hint_strip_style dk_hint_strip_style_stock(void)
{
    dk_hint_strip_style s = {DK_STRIP_HINT_H, DK_STRIP_HINT_TEXT_Y, DK_STRIP_HINT_RULE_STEP};
    return s;
}

/**
 * Draws the hint strip in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param text the hint; NULL or empty for the rule only
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_hint_strip_draw(const dk_canvas *c, const char *text,
                                      const dk_hint_strip_style *style)
{
    dk_hint_strip_style stock;
    int32_t width, left, step;
    if (!c || !c->fill_rect || !c->text || !c->text_width)
        return;
    if (!style) {
        stock = dk_hint_strip_style_stock();
        style = &stock;
    }
    step = style->rule_step < 1 ? 1 : style->rule_step;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, style->height - 1, 0);
    for (int32_t x = 0; x < (int32_t)c->width; x += step)
        c->fill_rect(c, x, 0, x, 0, 1);
    if (!text)
        return;
    width = c->text_width(c, text);
    left = ((int32_t)c->width - width) / 2;
    c->text(c, left < 0 ? 0 : left, style->text_y, text);
}
#endif
