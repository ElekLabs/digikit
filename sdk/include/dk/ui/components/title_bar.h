/**
 * @file dk/ui/components/title_bar.h
 * The title bar is the lit strip with the title at the top of a screen.
 *
 * Use it on a screen that your module draws. Give `dk_title_bar_draw` the box for the bar and the title text. The box is usually the title strip of `dk_layout_strips`.
 * The stock bar is 7 rows high. The 8th row of the title strip stays empty, and the content starts below it.
 *
 * Limits: the stock style shortens a title that is wider than 120 pixels to ".." and the end of the title. It does not shorten a title of more than 63 characters: the edge of the box cuts it.
 */
#ifndef DK_UI_COMPONENTS_TITLE_BAR_H
#define DK_UI_COMPONENTS_TITLE_BAR_H
/* For maintainers: the stock measurements are in <dk/ui/metrics/strips.h>. The draw is in runtime/apps/ui-components/src/title_bar.c, in the system package.
   The style crosses into the package, so `size` stays first (the growth rule is on `dk_param_row_style`). */
#include <dk/platform/canvas.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/strips.h>

enum { DK_TITLE_BAR_TEXT_MAX = 63 /**< a title of more characters than this is never shortened */ };

/** The size of the first version of `dk_title_bar_style`: the least `size` a style may have. Never changes. */
enum { DK_TITLE_BAR_STYLE_SIZE_V1 = 28 };

/** The measurements of a title bar. Get the stock values with `dk_title_bar_style_stock`, change the fields that you need, and give the struct to `dk_title_bar_draw`. */
typedef struct dk_title_bar_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_title_bar_style_stock` sets it; do not change it */
    int32_t height; /**< the rows of the bar, from the top of the box */
    int32_t
        centred; /**< not 0: the text is in the centre of the box, and does not start left of `text_x` */
    int32_t
        text_x; /**< the left column of the text; for a centred text, the smallest left column */
    int32_t text_y; /**< the top row of the text */
    int32_t round;  /**< not 0: the four corner pixels of the bar stay dark */
    int32_t
        shorten_px; /**< a title wider than this many pixels is shortened to ".." and its end. The result has as many characters as fit this width from the start of the title. 0 or less: never shorten */
} dk_title_bar_style;

/**
 * Returns the style of the stock title bar.
 * @return the style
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
 * Draws the title bar in the box `c`.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect`, `invert_rect` or `text` call
 * @param text the title, ended by NUL; NULL draws the bar without text
 * @param style the measurements, from `dk_title_bar_style_stock`; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.4
 */
void dk_title_bar_draw(const dk_canvas *c, const char *text, const dk_title_bar_style *style);
#endif
