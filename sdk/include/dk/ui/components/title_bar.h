/* <dk/ui/components/title_bar.h>: the title bar of a screen. It fills the box it is given: a lit bar across the full width of the box, `style->height` rows high from the box's top
   (the stock bar: 7 rows, the 8th row of the strip is the empty separator, <dk/ui/metrics/strips.h>), the text in the small font, centred across the box (the stock title is centred) or from the text origin. Long text runs to the box's edge and is cut there. The stock title also has
   1 pixel rounded ends (`style->round`) and shortens a long title to ".." and its tail (`style->shorten_px`): both on in the stock style (<dk/ui/metrics/strips.h>, finding 203). The box
   is the title strip of `dk_layout_strips` (<dk/ui/layout/strips.h>); the content starts below it. */
#ifndef DK_UI_COMPONENTS_TITLE_BAR_H
#define DK_UI_COMPONENTS_TITLE_BAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/strips.h>

enum { DK_TITLE_BAR_TEXT_MAX = 63 /* the characters of a title that are looked at */ };

/** The measurements inside a title bar. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_title_bar_style {
    int32_t height; /**< rows of the lit bar, from the top of the box */
    int32_t
        centred; /**< nonzero: the text is centred across the box (its left column is then `text_x` at the least) */
    int32_t text_x; /**< the text's left column when not centred */
    int32_t text_y; /**< the text's top row */
    int32_t round;  /**< nonzero: the four corner pixels of the bar stay dark */
    int32_t
        shorten_px; /**< a title wider than this becomes ".." and its last n - 2 characters (n: the characters of its start that fit); 0 never shortens */
} dk_title_bar_style;

/**
 * The stock style, from <dk/ui/metrics/strips.h>.
 * @return the stock measurements
 */
static inline dk_title_bar_style dk_title_bar_style_stock(void)
{
    dk_title_bar_style s = {DK_STRIP_TITLE_BAR_H,  DK_STRIP_TITLE_CENTRED,
                            DK_STRIP_TITLE_TEXT_X, DK_STRIP_TITLE_TEXT_Y,
                            DK_STRIP_TITLE_ROUND,  DK_STRIP_TITLE_SHORTEN_PX};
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
    char head[DK_TITLE_BAR_TEXT_MAX + 1];
    int32_t last;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text)
        return;
    if (!style) {
        stock = dk_title_bar_style_stock();
        style = &stock;
    }
    last = style->height - 1;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, last, 0);
    if (text && style->shorten_px > 0 && c->text_width &&
        c->text_width(c, text) > style->shorten_px) {
        /* n characters of the start fit: the title is ".." and the last n - 2 characters */
        uint32_t len = 0, fit, from;
        len = dk_text_fit_append(head, 0, DK_TITLE_BAR_TEXT_MAX, text, DK_TITLE_BAR_TEXT_MAX);
        fit = dk_text_fit(c, head, len, style->shorten_px);
        if (text[len] == 0 && fit >= 2 && fit < len) {
            from = len - (fit - 2);
            head[0] = '.';
            head[1] = '.';
            for (uint32_t i = 2; i < fit; i++)
                head[i] = text[from + i - 2];
            head[fit] = 0;
            text = head;
        }
    }
    if (text) {
        int32_t left = style->text_x;
        if (style->centred && c->text_width) {
            left =
                (int32_t)c->width / 2 -
                c->text_width(c, text) /
                    2; /* the stock centre: x - width / 2, the half cut down (finding 203 section 1) */
            left = left < style->text_x ? style->text_x : left;
        }
        c->text(c, left, style->text_y, text);
    }
    c->invert_rect(c, 0, 0, (int32_t)c->width - 1, last);
    if (style->round && c->width >= 2 && last >= 1) {
        const int32_t right = (int32_t)c->width - 1;
        c->fill_rect(c, 0, 0, 0, 0, 0);
        c->fill_rect(c, right, 0, right, 0, 0);
        c->fill_rect(c, 0, last, 0, last, 0);
        c->fill_rect(c, right, last, right, last, 0);
    }
}
#endif
