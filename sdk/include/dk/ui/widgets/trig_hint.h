/* <dk/ui/widgets/trig_hint.h>: the footer hint of the screens that take the TRIG keys, as the stock draws it (finding 211 [D]; nine stock views use the same text): the text "TRG 1-16" (the last key is the caller's: a Syntakt screen for 12 tracks says "TRG 1-12") and,
   to its right, a small picture of the trig pad, a 4 x 2 grid of 2 x 2 pixel squares at a pitch of 3 (the pad's two rows of keys). It sits at fixed columns of the box it is given
   (<dk/ui/metrics/track_grid.h>), the box being the screen, so the stock footer is not centred. Display only. */
#ifndef DK_UI_WIDGETS_TRIG_HINT_H
#define DK_UI_WIDGETS_TRIG_HINT_H
#include <dk/platform/canvas.h>
#include <stdint.h>
#include <dk/ui/metrics/track_grid.h>

/** The measurements of the hint. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_trig_hint_style {
    int32_t text_x; /**< the text's left column */
    int32_t text_y; /**< the text's top row */
    int32_t pad_x;  /**< the pad's left column */
    int32_t pad_y;  /**< the pad's top row */
} dk_trig_hint_style;

/**
 * The stock style, from <dk/ui/metrics/track_grid.h>.
 * @return the stock measurements
 */
static inline dk_trig_hint_style dk_trig_hint_style_stock(void)
{
    dk_trig_hint_style s = {DK_TRIG_HINT_X, DK_TRIG_HINT_Y, DK_TRIG_HINT_PAD_X, DK_TRIG_HINT_PAD_Y};
    return s;
}

/**
 * Draws the hint in `c`.
 * @param c the box the style's columns and rows are in; NULL or a canvas without `fill_rect` and `text` draws nothing
 * @param keys the last TRIG key the text names, 1 to 16; any other value is 16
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
