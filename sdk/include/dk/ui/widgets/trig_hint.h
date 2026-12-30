/**
 * @file dk/ui/widgets/trig_hint.h
 * The TRIG hint is the line at the bottom of a screen that says which TRIG keys you can use. It shows "TRG 1-16" and a small picture of the keys.
 *
 * Use it on a screen where the TRIG keys do something. Give `dk_trig_hint_draw` the box of the whole screen and the last key. It stands at a fixed place, not in the centre.
 */
#ifndef DK_UI_WIDGETS_TRIG_HINT_H
#define DK_UI_WIDGETS_TRIG_HINT_H
/* For maintainers: the stock hint is finding 211; nine stock views use the same text. The numbers are in <dk/ui/metrics/track_grid.h>. */
#include <dk/platform/canvas.h>
#include <stdint.h>
#include <dk/ui/metrics/track_grid.h>

/** The measurements of the TRIG hint. Get the stock values with `dk_trig_hint_style_stock`, change the fields that you need, and give the struct to `dk_trig_hint_draw`. */
typedef struct dk_trig_hint_style {
    int32_t text_x; /**< the left column of the text */
    int32_t text_y; /**< the top row of the text */
    int32_t pad_x;  /**< the left column of the picture of the keys */
    int32_t pad_y;  /**< the top row of the picture of the keys */
} dk_trig_hint_style;

/**
 * Returns the style of the stock hint.
 * @return the style
 */
static inline dk_trig_hint_style dk_trig_hint_style_stock(void)
{
    dk_trig_hint_style s = {DK_TRIG_HINT_X, DK_TRIG_HINT_Y, DK_TRIG_HINT_PAD_X, DK_TRIG_HINT_PAD_Y};
    return s;
}

/**
 * Draws the hint in the box `c`.
 * @param c the box of the screen; the call draws nothing when `c` is NULL or has no `fill_rect` or `text` call
 * @param keys the last TRIG key that the text names, 1 to 16; another value counts as 16
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_trig_hint_draw(const dk_canvas *c, uint32_t keys,
                                     const dk_trig_hint_style *style)
{
    dk_trig_hint_style stock;
    char text[] = "TRG 1-16";
    if (!c || !c->fill_rect || !c->text)
        return;
    if (!style) {
        stock = dk_trig_hint_style_stock();
        style = &stock;
    }
    if (keys >= 1 && keys < 10) {
        text[6] = (char)('0' + keys);
        text[7] = 0;
    } else if (keys >= 10 && keys < 16) {
        text[7] = (char)('0' + keys - 10);
    }
    c->text(c, style->text_x, style->text_y, text);
    for (int32_t row = 0; row < DK_TRIG_HINT_PAD_ROWS; row++) {
        for (int32_t col = 0; col < DK_TRIG_HINT_PAD_COLS; col++) {
            int32_t x = style->pad_x + col * DK_TRIG_HINT_PAD_PITCH;
            int32_t y = style->pad_y + row * DK_TRIG_HINT_PAD_PITCH;
            c->fill_rect(c, x, y, x + DK_TRIG_HINT_PAD_SQUARE - 1, y + DK_TRIG_HINT_PAD_SQUARE - 1,
                         1);
        }
    }
}

#endif
