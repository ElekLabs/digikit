/**
 * @file dk/ui/components/hint_strip.h
 * The hint strip is the line of help text at the bottom of a screen, under a dotted line.
 *
 * Use it on a screen that your module draws. Give `dk_hint_strip_draw` the box for the strip and the text. The box is usually the hint strip of `dk_layout_strips`.
 *
 * For a text at each end, such as `YES: USE` and `NO: CANCEL`, draw two strips with a `rule_step` of 0. Make the box of each strip as wide as its text.
 *
 * Limits: text that is wider than the box starts at the left edge, and the right edge cuts it.
 */
#ifndef DK_UI_COMPONENTS_HINT_STRIP_H
#define DK_UI_COMPONENTS_HINT_STRIP_H
/* For maintainers: the stock firmware has no hint strip (finding 188); the look is the choice of digikit. The measurements are in <dk/ui/metrics/strips.h>. */
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/strips.h>

/** The measurements of a hint strip. Get the stock values with `dk_hint_strip_style_stock`, change the fields that you need, and give the struct to `dk_hint_strip_draw`. */
typedef struct dk_hint_strip_style {
    int32_t height; /**< the rows of the strip, from the top of the box; the call clears them */
    int32_t text_y; /**< the top row of the text */
    int32_t
        rule_step; /**< the columns from one dot of the line to the next; a value below 1 draws no line */
} dk_hint_strip_style;

/**
 * Returns the style of the stock hint strip.
 * @return the style
 */
static inline dk_hint_strip_style dk_hint_strip_style_stock(void)
{
    dk_hint_strip_style s = {DK_STRIP_HINT_H, DK_STRIP_HINT_TEXT_Y, DK_STRIP_HINT_RULE_STEP};
    return s;
}

/**
 * Draws the hint strip in the box `c`.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect`, `text` or `text_width` call
 * @param text the hint, in the centre of the box; NULL or "" draws the dotted line only
 * @param style the measurements, from `dk_hint_strip_style_stock`; NULL for the stock style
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
    step = style->rule_step;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, style->height - 1, 0);
    for (int32_t x = 0; step > 0 && x < (int32_t)c->width; x += step)
        c->fill_rect(c, x, 0, x, 0, 1);
    if (!text)
        return;
    width = c->text_width(c, text);
    left = ((int32_t)c->width - width) / 2;
    c->text(c, left < 0 ? 0 : left, style->text_y, text);
}
#endif
