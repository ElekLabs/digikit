/* <dk/ui/components/title_bar.h>: the title bar of a screen. It fills the box it is given: a lit bar across the full width of the box, `style->height` rows high from the box's top
   (the stock title: 7 rows and the separator, <dk/ui/metrics/strips.h>), the text in the small font, centred across the box (the stock title is centred) or from the text origin. Long text runs to the box's edge and is cut there. The stock title also has
   1 pixel rounded ends and shortens a long title to ".." and its tail: not drawn yet (<dk/ui/metrics/strips.h>). The box
   is the title strip of `dk_layout_strips` (<dk/ui/layout/strips.h>); the content starts below it. */
#ifndef DK_UI_COMPONENTS_TITLE_BAR_H
#define DK_UI_COMPONENTS_TITLE_BAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/strips.h>

/** The measurements inside a title bar. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_title_bar_style {
    int32_t height; /**< rows of the lit bar, from the top of the box */
    int32_t centred; /**< nonzero: the text is centred across the box (its left column is then `text_x` at the least) */
    int32_t text_x;  /**< the text's left column when not centred */
    int32_t text_y; /**< the text's top row */
} dk_title_bar_style;

/**
 * The stock style, from <dk/ui/metrics/strips.h>.
 * @return the stock measurements
 */
static inline dk_title_bar_style dk_title_bar_style_stock(void)
{
    dk_title_bar_style s = {DK_STRIP_TITLE_H, DK_STRIP_TITLE_CENTRED, DK_STRIP_TITLE_TEXT_X, DK_STRIP_TITLE_TEXT_Y};
    return s;
}

/**
 * Draws the title bar in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param text the title; NULL for a bar without text
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_title_bar_draw(const dk_canvas *c, const char *text,
                                     const dk_title_bar_style *style)
{
    dk_title_bar_style stock;
    int32_t last;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text)
        return;
    if (!style) {
        stock = dk_title_bar_style_stock();
        style = &stock;
    }
    last = style->height - 1;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, last, 0);
    if (text) {
        int32_t left = style->text_x;
        if (style->centred && c->text_width) {
            left = ((int32_t)c->width - c->text_width(c, text)) / 2;
            left = left < style->text_x ? style->text_x : left;
        }
        c->text(c, left, style->text_y, text);
    }
    c->invert_rect(c, 0, 0, (int32_t)c->width - 1, last);
}
#endif
