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

/** The size of the first version of `dk_title_bar_style`: the least `size` a style may have. Never changes. */
enum { DK_TITLE_BAR_STYLE_SIZE_V1 = 28 };

/** The measurements inside a title bar. Plain data: copy the stock value, change a field, pass it. It crosses into the system package, so `size` comes first (the growth rule is on `dk_param_row_style`). */
typedef struct dk_title_bar_style {
    uint32_t size;  /**< bytes of this struct, written by `dk_title_bar_style_stock` */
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
    dk_title_bar_style s = {(uint32_t)sizeof(dk_title_bar_style),
                            DK_STRIP_TITLE_BAR_H,
                            DK_STRIP_TITLE_CENTRED,
                            DK_STRIP_TITLE_TEXT_X,
                            DK_STRIP_TITLE_TEXT_Y,
                            DK_STRIP_TITLE_ROUND,
                            DK_STRIP_TITLE_SHORTEN_PX};
    return s;
}

/**
 * Draws the title bar in `c`, which is its box. An import of the system package.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param text the title; NULL for a bar without text
 * @param style the measurements, made by `dk_title_bar_style_stock`; NULL for the stock style
 */
void dk_title_bar_draw(const dk_canvas *c, const char *text, const dk_title_bar_style *style);
#endif
