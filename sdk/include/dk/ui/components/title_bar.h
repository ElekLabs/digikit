/**
 * @file dk/ui/components/title_bar.h
 * The title bar is the lit strip with the title at the top of a screen.
 *
 * Use it on a screen that your module draws. Give `dk_title_bar_draw` the box for the bar and the title text. The box is usually the title strip of `dk_layout_strips`.
 * The stock bar is 7 rows high. The 8th row of the title strip stays empty, and the content starts below it.
 *
 * `dk_title_bar_plain_draw` is the second look: an unlit line with an optional icon and words at the left. It leaves a box at the right for a trailing part, such as the step squares of `dk_page_dots_steps_draw`.
 *
 * Limits: the stock style shortens a title that is wider than 120 pixels to ".." and the end of the title. It does not shorten a title of more than 63 characters: the edge of the box cuts it.
 */
#ifndef DK_UI_COMPONENTS_TITLE_BAR_H
#define DK_UI_COMPONENTS_TITLE_BAR_H
/* For maintainers: the stock measurements are in <dk/ui/metrics/strips.h>. The draw is in runtime/apps/ui-components/src/title_bar.c, in the system package.
   The plain look is digikit's own; its draw is src/title_bar_plain.c, compiled into whoever uses it.
   The style crosses into the package, so `size` stays first (the growth rule is on `dk_param_row_style`). */
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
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

/** The measurements of a plain title bar. Get the values with `dk_title_bar_plain_style_stock` or `dk_title_bar_plain_style_over_page`. */
typedef struct dk_title_bar_plain_style {
    int32_t height;       /**< the rows of the bar; the call clears them */
    int32_t text_x;       /**< the left column of the icon, or of the words without an icon */
    int32_t text_y;       /**< the top row of the words */
    int32_t icon_y;       /**< the top row of the icon */
    int32_t icon_gap;     /**< the columns between the icon and the words */
    int32_t trailing_y;   /**< the top row of the trailing box */
    int32_t trailing_end; /**< the columns right of the trailing box */
    int32_t rule_step; /**< the columns between the dots of a line in the last row; 0 for no line */
} dk_title_bar_plain_style;

/**
 * Returns the style of a plain title bar on a screen of your own.
 * @return the style
 */
static inline dk_title_bar_plain_style dk_title_bar_plain_style_stock(void)
{
    return (dk_title_bar_plain_style){DK_STRIP_PLAIN_H,
                                      DK_STRIP_TITLE_TEXT_X,
                                      DK_STRIP_PLAIN_TEXT_Y,
                                      DK_STRIP_PLAIN_ICON_Y,
                                      DK_STRIP_PLAIN_ICON_GAP,
                                      DK_STRIP_PLAIN_TRAILING_Y,
                                      DK_STRIP_PLAIN_TRAILING_END,
                                      0};
}

/**
 * Returns the style of a plain title bar that covers the header of a stock page: more rows, and a dotted line below.
 * @return the style
 */
static inline dk_title_bar_plain_style dk_title_bar_plain_style_over_page(void)
{
    return (dk_title_bar_plain_style){DK_STRIP_OVER_PAGE_H,        DK_STRIP_TITLE_TEXT_X,
                                      DK_STRIP_OVER_PAGE_TEXT_Y,   DK_STRIP_PLAIN_ICON_Y,
                                      DK_STRIP_PLAIN_ICON_GAP,     DK_STRIP_OVER_PAGE_TRAILING_Y,
                                      DK_STRIP_PLAIN_TRAILING_END, DK_STRIP_OVER_PAGE_RULE_STEP};
}

/**
 * Draws a plain title bar at the top of the box `c`: an unlit line with an icon and words at the left.
 * @param c the box, usually the screen; NULL or a canvas without a `fill_rect` or `text` call draws nothing, and the trailing box is then empty
 * @param icon a glyph before the words; NULL for none
 * @param text the words; NULL for none
 * @param trailing_w the width of the trailing box at the right; 0 for none. The words are cut a few columns before it
 * @param style the measurements; NULL for the style of a screen
 * @return the trailing box, in which you draw the trailing part
 */
dk_sub_canvas dk_title_bar_plain_draw(const dk_canvas *c, const dk_glyph *icon, const char *text,
                                      int32_t trailing_w, const dk_title_bar_plain_style *style);
#endif
